//! The download and disk write speeds over the last few minutes, and their
//! graph.

use iced::widget::canvas::{self, Cache, Frame, Geometry, LineDash, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Theme, mouse};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::library::human_size;
use crate::theme;

/// How many one-second samples the graph keeps: three minutes.
pub const SAMPLES: usize = 180;

/// Both speeds at one moment, in bytes per second.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sample {
    /// Data arriving from the content servers, as served (compressed).
    pub download: u64,
    /// Files being written, uncompressed.
    pub disk: u64,
}

/// The last [`SAMPLES`] samples, oldest first. A fixed ring: pushing a
/// sample never allocates.
#[derive(Debug)]
pub struct History {
    samples: [Sample; SAMPLES],
    /// When each sample was taken, as Unix seconds.
    times: [u64; SAMPLES],
    /// Where the next sample goes.
    next: usize,
    len: usize,
    /// Samples pushed in all, so bars can group whole seconds the same way
    /// from one sample to the next.
    pushed: u64,
}

impl Default for History {
    fn default() -> Self {
        History {
            samples: [Sample::default(); SAMPLES],
            times: [0; SAMPLES],
            next: 0,
            len: 0,
            pushed: 0,
        }
    }
}

impl History {
    /// Adds a sample taken at `at`, in Unix seconds.
    pub fn push(&mut self, sample: Sample, at: u64) {
        self.samples[self.next] = sample;
        self.times[self.next] = at;
        self.next = (self.next + 1) % SAMPLES;
        self.len = (self.len + 1).min(SAMPLES);
        self.pushed += 1;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// The samples, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = Sample> + '_ {
        let start = (self.next + SAMPLES - self.len) % SAMPLES;
        (0..self.len).map(move |i| self.samples[(start + i) % SAMPLES])
    }

    /// The newest sample.
    pub fn current(&self) -> Option<Sample> {
        (self.len > 0).then(|| self.samples[(self.next + SAMPLES - 1) % SAMPLES])
    }

    /// The samples grouped into bars of `per_bar` seconds, newest first. A
    /// bar holds the same seconds however many samples follow, so bars don't
    /// shift as the graph moves; the newest bar fills up as its seconds
    /// arrive.
    pub fn bars(&self, per_bar: usize) -> impl Iterator<Item = Bar> + '_ {
        let per_bar = per_bar.max(1) as u64;
        let first = self.pushed - self.len as u64;
        let newest = self.pushed.saturating_sub(1) / per_bar;
        let oldest = first / per_bar;
        let start = (self.next + SAMPLES - self.len) % SAMPLES;
        (oldest..=newest).rev().filter(|_| self.len > 0).map(move |bar| {
            let from = (bar * per_bar).max(first);
            let to = ((bar + 1) * per_bar).min(self.pushed);
            let slot = |g: u64| (start + (g - first) as usize) % SAMPLES;
            let sum = (from..to)
                .map(|g| self.samples[slot(g)])
                .fold(Sample::default(), |sum, s| Sample {
                    download: sum.download + s.download,
                    disk: sum.disk + s.disk,
                });
            let seconds = to - from;
            Bar {
                back: newest - bar,
                average: Sample {
                    download: sum.download / seconds,
                    disk: sum.disk / seconds,
                },
                span: (self.times[slot(from)], self.times[slot(to - 1)]),
            }
        })
    }

    /// The fastest of each speed still in the history.
    pub fn peak(&self) -> Sample {
        self.iter().fold(Sample::default(), |peak, s| Sample {
            download: peak.download.max(s.download),
            disk: peak.disk.max(s.disk),
        })
    }
}

/// A bar of the graph: a few seconds of samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    /// How many bars back from the newest it is.
    pub back: u64,
    /// Both speeds, averaged over its seconds.
    pub average: Sample,
    /// When its oldest and newest samples were taken, as Unix seconds.
    pub span: (u64, u64),
}

/// When a bar's seconds were, for its hover card, as a time of day in `zone`:
/// "14:32:07", or "14:32:05–14:32:07" for a bar of several seconds.
pub fn when((from, to): (u64, u64), zone: &TimeZone) -> String {
    let clock = |seconds: u64| {
        i64::try_from(seconds)
            .ok()
            .and_then(|s| Timestamp::from_second(s).ok())
            .map_or_else(String::new, |t| {
                t.to_zoned_datetime(zone.clone()).strftime("%H:%M:%S").to_string()
            })
    };
    if from == to {
        clock(to)
    } else {
        format!("{}–{}", clock(from), clock(to))
    }
}

/// A speed in bytes and bits per second: "12.3 MB/s · 98.4 Mbit/s".
pub fn verbose(bytes_per_sec: u64) -> String {
    let bits = human_size(bytes_per_sec.saturating_mul(8));
    let bits = bits.strip_suffix('B').map_or(bits.clone(), |unit| format!("{unit}bit"));
    format!("{}/s · {bits}/s", human_size(bytes_per_sec))
}

/// The speed at the top of the graph: a little above the peak, so the line
/// never touches the edge. The bandwidth limit raises it only when it is near
/// the peak; a limit far above it would flatten the lines to the floor.
pub fn scale_top(peak: u64, limit: u64) -> u64 {
    let shown = if limit > 0 && limit <= peak.saturating_mul(2) {
        peak.max(limit)
    } else {
        peak
    };
    (shown.saturating_add(shown / 8)).max(1)
}

/// The colour of each speed, for the graph and its legend.
pub const DOWNLOAD_COLOR: Color = theme::ACCENT;
pub const DISK_COLOR: Color = theme::TEXT;

/// The width a bar of the download speed aims for, gap included.
const BAR_PITCH: f32 = 6.0;
const BAR_GAP: f32 = 2.0;

/// The graph of a [`History`]: the download speed as bars, the disk write
/// speed as a line over them, and a dashed line at the bandwidth limit. The
/// background is left clear, so it can sit over a picture. It draws into
/// `cache`, so it is only drawn again when the cache is cleared (a new
/// sample, a new limit) or the graph changes size. Hovering a bar lights it
/// and shows both speeds for its seconds in a card.
pub struct Graph<'a> {
    pub history: &'a History,
    /// Bytes per second; 0 for no limit.
    pub limit: u64,
    pub cache: &'a Cache,
}

/// Where the pointer is over the graph, if it is. Kept in the canvas, so
/// hovering redraws the graph and nothing else.
#[derive(Default)]
pub struct Hover(Option<Point>);

/// How the graph's width splits into seconds and bars.
struct Layout {
    /// The width of one second.
    second: f32,
    per_bar: usize,
    /// The width of one bar, gap included.
    pitch: f32,
}

impl Layout {
    fn new(width: f32) -> Layout {
        // Three minutes span the width, the newest second at the right edge.
        let second = width / SAMPLES as f32;
        let per_bar = (BAR_PITCH / second).ceil().max(1.0) as usize;
        Layout {
            second,
            per_bar,
            pitch: per_bar as f32 * second,
        }
    }
}

impl<Message> canvas::Program<Message> for Graph<'_> {
    type State = Hover;

    fn update(
        &self,
        hover: &mut Hover,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if !matches!(event, canvas::Event::Mouse(_)) {
            return None;
        }
        let at = cursor.position_in(bounds);
        (at != hover.0).then(|| {
            hover.0 = at;
            canvas::Action::request_redraw()
        })
    }

    fn draw(
        &self,
        hover: &Hover,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let graph = self.cache.draw(renderer, bounds.size(), |frame| self.paint(frame));
        let Some(at) = hover.0 else { return vec![graph] };
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint_hover(&mut frame, at);
        vec![graph, frame.into_geometry()]
    }
}

impl Graph<'_> {
    fn top(&self) -> f32 {
        let peak = self.history.peak();
        scale_top(peak.download.max(peak.disk), self.limit) as f32
    }

    fn paint(&self, frame: &mut Frame) {
        let (width, height) = (frame.width(), frame.height());
        let top = self.top();
        let y = |rate: u64| height - rate as f32 / top * height;
        let Layout { second, per_bar, pitch } = Layout::new(width);

        for bar in self.history.bars(per_bar) {
            fill_bar(frame, bar, pitch, top, DOWNLOAD_COLOR);
        }

        if self.limit > 0 && (self.limit as f32) < top {
            let at = y(self.limit);
            frame.stroke(
                &Path::line(Point::new(0.0, at), Point::new(width, at)),
                Stroke {
                    line_dash: LineDash {
                        segments: &[4.0, 4.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(theme::FAINT).with_width(1.0)
                },
            );
        }

        let len = self.history.len();
        if len < 2 {
            return;
        }
        let disk = Path::new(|path| {
            for (i, sample) in self.history.iter().enumerate() {
                let point = Point::new(width - (len - i) as f32 * second + second / 2.0, y(sample.disk));
                if i == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
        });
        frame.stroke(
            &disk,
            Stroke::default()
                .with_color(DISK_COLOR)
                .with_width(1.5)
                .with_line_join(canvas::LineJoin::Round),
        );
    }

    /// The bar under the pointer, lit, and a card with its seconds' speeds
    /// beside it, kept inside the graph.
    fn paint_hover(&self, frame: &mut Frame, at: Point) {
        let width = frame.width();
        let layout = Layout::new(width);
        let back = ((width - at.x) / layout.pitch).max(0.0) as u64;
        let Some(bar) = self.history.bars(layout.per_bar).find(|b| b.back == back) else {
            return;
        };
        fill_bar(frame, bar, layout.pitch, self.top(), theme::ACCENT_HOVER);

        let lines = [
            ("Download", verbose(bar.average.download)),
            ("Disk write", format!("{}/s", human_size(bar.average.disk))),
        ];
        let size = iced::Size::new(CARD_WIDTH, CARD_PADDING * 2.0 + LINE * 3.0);
        let bar_right = width - back as f32 * layout.pitch;
        // Beside the bar, on whichever side has room.
        let x = if bar_right + 8.0 + size.width <= width {
            bar_right + 8.0
        } else {
            (bar_right - layout.pitch - 8.0 - size.width).max(0.0)
        };
        let corner = Point::new(x, (frame.height() - size.height).max(0.0) / 2.0);
        let card = Path::rounded_rectangle(corner, size, theme::RADIUS.into());
        frame.fill(&card, theme::SURFACE_LOW);
        frame.stroke(&card, Stroke::default().with_color(theme::BORDER).with_width(1.0));

        let text = |content: String, row: usize, right: bool, color: Color, font: iced::Font| canvas::Text {
            content,
            position: Point::new(
                if right {
                    corner.x + size.width - CARD_PADDING
                } else {
                    corner.x + CARD_PADDING
                },
                corner.y + CARD_PADDING + row as f32 * LINE,
            ),
            color,
            size: CARD_TEXT.into(),
            font,
            align_x: if right {
                iced::alignment::Horizontal::Right.into()
            } else {
                iced::alignment::Horizontal::Left.into()
            },
            ..canvas::Text::default()
        };
        frame.fill_text(text(
            when(bar.span, &TimeZone::system()),
            0,
            false,
            theme::MUTED,
            theme::MEDIUM,
        ));
        for (row, (label, value)) in lines.into_iter().enumerate() {
            frame.fill_text(text(label.to_owned(), row + 1, false, theme::MUTED, theme::BODY));
            frame.fill_text(text(value, row + 1, true, theme::TEXT, theme::MEDIUM));
        }
    }
}

/// The hover card's size and type.
const CARD_WIDTH: f32 = 250.0;
const CARD_PADDING: f32 = 8.0;
const CARD_TEXT: f32 = 12.0;
const LINE: f32 = 16.0;

/// Draws a bar of the download speed: `back` bars from the right edge, as
/// tall as its average download against `top`.
fn fill_bar(frame: &mut Frame, bar: Bar, pitch: f32, top: f32, color: Color) {
    let height = frame.height();
    let bar_height = bar.average.download as f32 / top * height;
    if bar_height <= 0.0 {
        return;
    }
    let right = frame.width() - bar.back as f32 * pitch;
    frame.fill_rectangle(
        Point::new(right - pitch + BAR_GAP / 2.0, height - bar_height),
        iced::Size::new((pitch - BAR_GAP).max(1.0), bar_height),
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(download: u64, disk: u64) -> Sample {
        Sample { download, disk }
    }

    #[test]
    fn starts_empty() {
        let history = History::default();
        assert_eq!(history.len(), 0);
        assert_eq!(history.current(), None);
        assert_eq!(history.peak(), Sample::default());
        assert_eq!(history.iter().count(), 0);
    }

    #[test]
    fn keeps_samples_oldest_first() {
        let mut history = History::default();
        for s in [sample(10, 40), sample(30, 20), sample(20, 60)] {
            history.push(s, 0);
        }
        assert_eq!(
            history.iter().collect::<Vec<_>>(),
            [sample(10, 40), sample(30, 20), sample(20, 60)]
        );
        assert_eq!(history.current(), Some(sample(20, 60)));
    }

    #[test]
    fn peaks_each_speed_on_its_own() {
        let mut history = History::default();
        for s in [sample(10, 40), sample(30, 20), sample(20, 60)] {
            history.push(s, 0);
        }
        assert_eq!(history.peak(), sample(30, 60));
    }

    #[test]
    fn drops_the_oldest_when_full() {
        let mut history = History::default();
        for rate in 0..SAMPLES as u64 + 5 {
            history.push(sample(rate, 0), 0);
        }
        assert_eq!(history.len(), SAMPLES);
        assert_eq!(history.iter().next(), Some(sample(5, 0)));
        assert_eq!(history.current(), Some(sample(SAMPLES as u64 + 4, 0)));
        assert!(
            history
                .iter()
                .zip(history.iter().skip(1))
                .all(|(a, b)| b.download == a.download + 1)
        );
    }

    #[test]
    fn peak_forgets_what_fell_out() {
        let mut history = History::default();
        history.push(sample(1_000, 2_000), 0);
        for _ in 0..SAMPLES {
            history.push(sample(5, 7), 0);
        }
        assert_eq!(history.peak(), sample(5, 7));
    }

    #[test]
    fn bars_average_whole_groups_newest_first() {
        let mut history = History::default();
        for rate in [1, 2, 3, 4, 5, 6, 7] {
            history.push(sample(rate, 0), 1_000 + rate);
        }
        // Seconds 0-2, 3-5, and 6 so far.
        let bars: Vec<_> = history.bars(3).map(|b| (b.back, b.average.download, b.span)).collect();
        assert_eq!(
            bars,
            [(0, 7, (1_007, 1_007)), (1, 5, (1_004, 1_006)), (2, 2, (1_001, 1_003))]
        );
    }

    #[test]
    fn bars_keep_their_seconds_as_samples_arrive() {
        let mut history = History::default();
        for rate in 0..SAMPLES as u64 + 1 {
            history.push(sample(rate, 0), 0);
        }
        // The oldest second (0) fell out: the first bar holds 1 and 2 only,
        // not a new grouping of 1, 2 and 3.
        let bars: Vec<_> = history.bars(3).map(|b| (b.back, b.average.download)).collect();
        assert_eq!(bars.last(), Some(&(60, 1)));
        assert_eq!(bars[0], (0, SAMPLES as u64));
    }

    #[test]
    fn bars_average_the_disk_speed_too() {
        let mut history = History::default();
        for (at, s) in [(50, sample(1, 10)), (51, sample(3, 30))] {
            history.push(s, at);
        }
        let bar = history.bars(2).next().unwrap();
        assert_eq!(bar.average, sample(2, 20));
        assert_eq!(bar.span, (50, 51));
    }

    #[test]
    fn hover_card_says_when() {
        // 2026-12-08 14:32:07 UTC.
        let at = 1_796_740_327;
        assert_eq!(when((at, at), &TimeZone::UTC), "14:32:07");
        assert_eq!(when((at - 2, at), &TimeZone::UTC), "14:32:05–14:32:07");
        let utc_plus_one = TimeZone::fixed(jiff::tz::offset(1));
        assert_eq!(when((at, at), &utc_plus_one), "15:32:07");
    }

    #[test]
    fn hover_card_gives_bytes_and_bits() {
        assert_eq!(verbose(12_300_000), "12.3 MB/s · 98.4 Mbit/s");
        assert_eq!(verbose(500), "500 B/s · 4.0 Kbit/s");
    }

    #[test]
    fn no_bars_when_empty() {
        assert_eq!(History::default().bars(3).count(), 0);
    }

    #[test]
    fn scale_sits_above_the_peak() {
        assert_eq!(scale_top(800, 0), 900);
        assert_eq!(scale_top(0, 0), 1);
    }

    #[test]
    fn scale_includes_a_nearby_limit() {
        assert_eq!(scale_top(800, 1_000), 1_125);
        // A limit below the peak (just set, say) doesn't lower the scale.
        assert_eq!(scale_top(800, 400), 900);
    }

    #[test]
    fn scale_ignores_a_faraway_limit() {
        assert_eq!(scale_top(800, 100_000), 900);
    }
}
