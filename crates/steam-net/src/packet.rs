//! CM packet framing.
//!
//! Every message we use has a protobuf header (`MsgHdrProtoBuf`):
//!
//! ```text
//! u32 LE  emsg | PROTO_MASK
//! u32 LE  header length
//! [..]    CMsgProtoBufHeader
//! [..]    body (a protobuf message)
//! ```
//!
//! A few legacy messages still use the fixed 36-byte `ExtendedClientMsgHdr`
//! instead (`emsg` without the mask, then size 36, version 2, job ids, canary
//! 239, steamid, session id). Their bodies are packed C structs, not protobuf;
//! [`Packet::protobuf`] tells the two apart.
//!
//! Over WebSocket each binary frame holds exactly one packet.
//! `EMsg::Multi` bundles several packets, optionally gzipped; see [`expand_multi`].

use std::io::Read;

use bytes::{Buf, Bytes};
use prost::Message;
use steam_proto::{CMsgMulti, CMsgProtoBufHeader, EMsg, PROTO_MASK};

use crate::{Error, Result};

/// One decoded CM packet. Cheap to clone: the body is reference counted.
#[derive(Debug, Clone)]
pub struct Packet {
    pub emsg: EMsg,
    /// For legacy packets, filled in from the fixed header (job ids, steamid, session).
    pub header: CMsgProtoBufHeader,
    pub body: Bytes,
    /// `false` for legacy packets, whose body is not a protobuf message.
    pub protobuf: bool,
}

const EXTENDED_HEADER_SIZE: u8 = 36;
const EXTENDED_HEADER_VERSION: u16 = 2;
const EXTENDED_HEADER_CANARY: u8 = 239;

impl Packet {
    pub fn new(emsg: EMsg, header: CMsgProtoBufHeader, body: &impl Message) -> Self {
        Packet {
            emsg,
            header,
            body: body.encode_to_vec().into(),
            protobuf: true,
        }
    }

    /// Decodes the body as protobuf message `M`.
    pub fn decode_body<M: Message + Default>(&self) -> Result<M> {
        if !self.protobuf {
            return Err(Error::Malformed("legacy packet has no protobuf body"));
        }
        Ok(M::decode(self.body.clone())?)
    }

    pub fn encode(&self) -> Vec<u8> {
        let header_len = self.header.encoded_len();
        let mut out = Vec::with_capacity(8 + header_len + self.body.len());
        out.extend_from_slice(&(self.emsg.raw() | PROTO_MASK).to_le_bytes());
        out.extend_from_slice(&(header_len as u32).to_le_bytes());
        self.header.encode(&mut out).expect("Vec<u8> grows as needed");
        out.extend_from_slice(&self.body);
        out
    }

    pub fn decode(mut data: Bytes) -> Result<Self> {
        if data.len() < 8 {
            return Err(Error::Malformed("packet shorter than its header"));
        }
        let raw = data.get_u32_le();
        if raw & PROTO_MASK == 0 {
            return Self::decode_extended(raw, data);
        }
        let header_len = data.get_u32_le() as usize;
        if data.len() < header_len {
            return Err(Error::Malformed("header length past end of packet"));
        }
        let header = CMsgProtoBufHeader::decode(data.split_to(header_len))?;
        Ok(Packet {
            emsg: EMsg::from_raw(raw),
            header,
            body: data,
            protobuf: true,
        })
    }

    /// Decodes a legacy packet with an `ExtendedClientMsgHdr`; `data` starts after the emsg.
    fn decode_extended(raw: u32, mut data: Bytes) -> Result<Self> {
        if data.len() < EXTENDED_HEADER_SIZE as usize - 4 {
            return Err(Error::Malformed("legacy packet shorter than its header"));
        }
        let size = data.get_u8();
        let version = data.get_u16_le();
        if size != EXTENDED_HEADER_SIZE || version != EXTENDED_HEADER_VERSION {
            return Err(Error::Malformed("unknown legacy header"));
        }
        let jobid_target = data.get_u64_le();
        let jobid_source = data.get_u64_le();
        if data.get_u8() != EXTENDED_HEADER_CANARY {
            return Err(Error::Malformed("bad legacy header canary"));
        }
        let steamid = data.get_u64_le();
        let client_sessionid = data.get_i32_le();
        Ok(Packet {
            emsg: EMsg::from_raw(raw),
            header: CMsgProtoBufHeader {
                steamid: Some(steamid),
                client_sessionid: Some(client_sessionid),
                jobid_source: Some(jobid_source),
                jobid_target: Some(jobid_target),
                ..Default::default()
            },
            body: data,
            protobuf: false,
        })
    }
}

/// Unpacks an `EMsg::Multi` body into the packets it carries.
///
/// The payload is a sequence of `u32 LE length` + packet, gzipped when
/// `size_unzipped` is non-zero. Nested `Multi` packets are expanded too.
pub fn expand_multi(multi: &CMsgMulti) -> Result<Vec<Packet>> {
    let raw = multi.message_body();
    let mut payload = if multi.size_unzipped() > 0 {
        let mut out = Vec::with_capacity(multi.size_unzipped() as usize);
        flate2::read::GzDecoder::new(raw).read_to_end(&mut out)?;
        Bytes::from(out)
    } else {
        Bytes::copy_from_slice(raw)
    };

    let mut packets = Vec::new();
    while payload.has_remaining() {
        if payload.len() < 4 {
            return Err(Error::Malformed("truncated Multi length prefix"));
        }
        let len = payload.get_u32_le() as usize;
        if payload.len() < len {
            return Err(Error::Malformed("Multi entry past end of payload"));
        }
        // A bad entry only loses itself: the length prefix still finds the next one.
        let entry = Packet::decode(payload.split_to(len)).and_then(|packet| {
            if packet.emsg == EMsg::Multi {
                expand_multi(&packet.decode_body()?)
            } else {
                Ok(vec![packet])
            }
        });
        match entry {
            Ok(entry) => packets.extend(entry),
            Err(err) => tracing::warn!(%err, "skipping bad entry in Multi"),
        }
    }
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use steam_proto::{CMsgClientHeartBeat, CMsgClientHello};

    use super::*;

    fn header(job: u64) -> CMsgProtoBufHeader {
        CMsgProtoBufHeader {
            steamid: Some(76561197960265728),
            client_sessionid: Some(1234),
            jobid_source: Some(job),
            ..Default::default()
        }
    }

    #[test]
    fn round_trip() {
        let hello = CMsgClientHello {
            protocol_version: Some(65580),
        };
        let packet = Packet::new(EMsg::ClientHello, header(7), &hello);
        let bytes = packet.encode();

        assert_eq!(&bytes[..4], &(9805u32 | PROTO_MASK).to_le_bytes());
        let header_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(header_len, packet.header.encoded_len());

        let decoded = Packet::decode(bytes.into()).unwrap();
        assert_eq!(decoded.emsg, EMsg::ClientHello);
        assert_eq!(decoded.header, header(7));
        assert_eq!(decoded.decode_body::<CMsgClientHello>().unwrap(), hello);
    }

    #[test]
    fn unset_job_ids_read_as_none_value() {
        let packet = Packet::new(
            EMsg::ClientHeartBeat,
            Default::default(),
            &CMsgClientHeartBeat::default(),
        );
        let decoded = Packet::decode(packet.encode().into()).unwrap();
        assert_eq!(decoded.header.jobid_target(), u64::MAX);
    }

    fn extended_packet(emsg: u32, canary: u8, body: &[u8]) -> Vec<u8> {
        let mut out = emsg.to_le_bytes().to_vec();
        out.push(36);
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&u64::MAX.to_le_bytes()); // target job
        out.extend_from_slice(&5u64.to_le_bytes()); // source job
        out.push(canary);
        out.extend_from_slice(&76561197960265728u64.to_le_bytes());
        out.extend_from_slice(&(-7i32).to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn decodes_legacy_header() {
        let bytes = extended_packet(782, 239, &[0xAA, 0xBB]);
        assert_eq!(bytes.len(), 36 + 2);
        let p = Packet::decode(bytes.into()).unwrap();
        assert!(!p.protobuf);
        assert_eq!(p.emsg, EMsg::Other(782));
        assert_eq!(p.header.jobid_target(), u64::MAX);
        assert_eq!(p.header.jobid_source(), 5);
        assert_eq!(p.header.steamid(), 76561197960265728);
        assert_eq!(p.header.client_sessionid(), -7);
        assert_eq!(&p.body[..], &[0xAA, 0xBB]);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Packet::decode(Bytes::from_static(&[1, 2, 3])).is_err());
        // legacy emsg with a truncated header
        assert!(Packet::decode(Bytes::from_static(&[1, 0, 0, 0, 0, 0, 0, 0])).is_err());
        // legacy header with a wrong canary
        assert!(Packet::decode(extended_packet(782, 0, &[]).into()).is_err());
        // header length larger than the packet
        let mut bad = (703u32 | PROTO_MASK).to_le_bytes().to_vec();
        bad.extend_from_slice(&100u32.to_le_bytes());
        assert!(Packet::decode(bad.into()).is_err());
    }

    fn multi_payload(packets: &[Packet]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in packets {
            let bytes = p.encode();
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        out
    }

    fn sample() -> Vec<Packet> {
        vec![
            Packet::new(EMsg::ClientHeartBeat, header(1), &CMsgClientHeartBeat::default()),
            Packet::new(
                EMsg::ClientHello,
                header(2),
                &CMsgClientHello {
                    protocol_version: Some(1),
                },
            ),
        ]
    }

    #[test]
    fn multi_plain() {
        let multi = CMsgMulti {
            size_unzipped: Some(0),
            message_body: Some(multi_payload(&sample())),
        };
        let out = expand_multi(&multi).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].emsg, EMsg::ClientHeartBeat);
        assert_eq!(out[1].header.jobid_source(), 2);
    }

    #[test]
    fn multi_gzipped_and_nested() {
        let inner = CMsgMulti {
            size_unzipped: Some(0),
            message_body: Some(multi_payload(&sample())),
        };
        let nested = Packet::new(EMsg::Multi, Default::default(), &inner);
        let payload = multi_payload(&[nested, sample().remove(0)]);

        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&payload).unwrap();
        let multi = CMsgMulti {
            size_unzipped: Some(payload.len() as u32),
            message_body: Some(gz.finish().unwrap()),
        };

        let emsgs: Vec<_> = expand_multi(&multi).unwrap().iter().map(|p| p.emsg).collect();
        assert_eq!(emsgs, [EMsg::ClientHeartBeat, EMsg::ClientHello, EMsg::ClientHeartBeat]);
    }

    #[test]
    fn multi_skips_only_the_bad_entry() {
        let good = sample();
        let mut payload = multi_payload(&good[..1]);
        let junk = [0xFFu8; 12];
        payload.extend_from_slice(&(junk.len() as u32).to_le_bytes());
        payload.extend_from_slice(&junk);
        let legacy = extended_packet(782, 239, &[1]);
        payload.extend_from_slice(&(legacy.len() as u32).to_le_bytes());
        payload.extend_from_slice(&legacy);
        payload.extend_from_slice(&multi_payload(&good[1..]));

        let multi = CMsgMulti {
            size_unzipped: Some(0),
            message_body: Some(payload),
        };
        let emsgs: Vec<_> = expand_multi(&multi).unwrap().iter().map(|p| p.emsg).collect();
        assert_eq!(emsgs, [EMsg::ClientHeartBeat, EMsg::Other(782), EMsg::ClientHello]);
    }
}
