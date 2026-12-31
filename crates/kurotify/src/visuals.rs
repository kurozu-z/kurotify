//! Local artwork overrides. Only opaque identifiers enter the interface settings.
use super::*;
use image::{AnimationDecoder, ImageDecoder, ImageFormat};
use std::io::{Cursor, Read};
use std::path::Path;

const MAX_FILE: u64 = 32 << 20;
const DIM: u8 = 55;

/// Display geometry for a custom image in Cinema Lyrics only, never an album cover or Canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum CoverShape {
    #[default]
    Square,
    FourFive,
    NineSixteen,
}
impl CoverShape {
    const ALL: [Self; 3] = [Self::Square, Self::FourFive, Self::NineSixteen];
    fn aspect(self) -> f32 {
        match self {
            Self::Square => 1.,
            Self::FourFive => 4. / 5.,
            Self::NineSixteen => 9. / 16.,
        }
    }
    fn is_square(&self) -> bool {
        *self == Self::Square
    }
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Style {
    wall: Option<String>,
    cover: Option<String>,
    songs: HashMap<String, String>,
    #[serde(skip_serializing_if = "CoverShape::is_square")]
    cover_shape: CoverShape,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    song_shapes: HashMap<String, CoverShape>,
    dim: Option<u8>,
    paused: bool,
}

#[derive(Clone)]
enum Target {
    Wall,
    Cover,
    Song(String),
}
impl Style {
    fn get(&self, target: &Target) -> Option<&str> {
        match target {
            Target::Wall => self.wall.as_deref(),
            Target::Cover => self.cover.as_deref(),
            Target::Song(uri) => self.songs.get(uri).map(String::as_str),
        }
    }
    fn playing(&self, uri: &str) -> Option<&str> {
        self.songs
            .get(uri)
            .map(String::as_str)
            .or(self.cover.as_deref())
    }
    fn shape(&self, target: &Target) -> CoverShape {
        match target {
            Target::Wall => CoverShape::Square,
            Target::Cover => self.cover_shape,
            Target::Song(uri) => self.song_shapes.get(uri).copied().unwrap_or_default(),
        }
    }
    fn playing_shape(&self, uri: &str) -> CoverShape {
        if self.songs.contains_key(uri) {
            self.song_shapes.get(uri).copied().unwrap_or_default()
        } else {
            self.cover_shape
        }
    }
    fn set_shape(&mut self, target: &Target, shape: CoverShape) {
        if self.get(target).is_none() {
            return;
        }
        match target {
            Target::Wall => {}
            Target::Cover => self.cover_shape = shape,
            Target::Song(uri) if shape.is_square() => {
                self.song_shapes.remove(uri);
            }
            Target::Song(uri) => {
                self.song_shapes.insert(uri.clone(), shape);
            }
        }
    }
    fn set(&mut self, target: Target, value: Option<String>) -> Option<String> {
        match target {
            Target::Wall => std::mem::replace(&mut self.wall, value),
            Target::Cover => {
                if value.is_none() {
                    self.cover_shape = CoverShape::default();
                }
                std::mem::replace(&mut self.cover, value)
            }
            Target::Song(uri) => match value {
                Some(v) => self.songs.insert(uri, v),
                None => {
                    self.song_shapes.remove(&uri);
                    self.songs.remove(&uri)
                }
            },
        }
    }
}
type Import = (String, Target, mpsc::Receiver<Option<Result<String, ()>>>);
#[derive(Default)]
pub struct Studio {
    pub(crate) tab: usize,
    upload: Option<Import>,
    wall: Slot,
    cover: Slot,
    dim: f32,
}

pub fn supported(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "gif" | "jpeg" | "jpg" | "png" | "webp"
        )
    })
}
fn path(id: &str) -> Option<PathBuf> {
    let uid = uuid::Uuid::parse_str(id).ok()?;
    Some(
        user_data::data_dir()
            .join("theme-media")
            .join(uid.to_string()),
    )
}
fn read(file: &Path) -> Option<Vec<u8>> {
    let f = std::fs::File::open(file).ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let mut bytes = Vec::new();
    f.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE).then_some(bytes)
}

struct Frame {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    delay: Option<Duration>,
}
// Decode only one frame ahead. Dropping the receiver stops the decoder, even when paused.
fn decode(bytes: &[u8], wall: bool, mut send: impl FnMut(Frame) -> bool) -> Option<()> {
    let format = image::guess_format(bytes).ok()?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif
    ) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(160 << 20);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    let emit = |img: image::DynamicImage, delay: Option<Duration>| {
        let max = if !wall {
            512
        } else if delay.is_some() {
            1440
        } else {
            2560
        };
        let img = if img.width().max(img.height()) > max {
            let filter = if delay.is_some() {
                image::imageops::FilterType::Nearest
            } else {
                image::imageops::FilterType::Triangle
            };
            img.resize(max, max, filter)
        } else {
            img
        };
        Frame {
            w: img.width(),
            h: img.height(),
            rgba: img.into_rgba8().into_raw(),
            delay,
        }
    };
    if format != ImageFormat::Gif {
        let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits);
        send(emit(reader.decode().ok()?, None));
        return Some(());
    }
    loop {
        let mut gif = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).ok()?;
        gif.set_limits(limits.clone()).ok()?;
        let (w, h) = gif.dimensions();
        if w.saturating_mul(h) > 8_388_608 {
            return None;
        }
        let mut count = 0;
        for frame in gif.into_frames() {
            let frame = frame.ok()?;
            let (n, d) = frame.delay().numer_denom_ms();
            let delay = Duration::from_millis((n / d.max(1)).max(33) as u64);
            if !send(emit(frame.into_buffer().into(), Some(delay))) {
                return Some(());
            }
            count += 1;
        }
        if count <= 1 {
            return (count == 1).then_some(());
        }
    }
}
fn store(file: &Path, wall: bool) -> Option<String> {
    let bytes = read(file)?;
    decode(&bytes, wall, |_| false)?;
    let id = uuid::Uuid::new_v4().to_string();
    user_data::write_settings(&path(&id)?, &bytes).ok()?;
    Some(id)
}

#[derive(Default)]
struct Slot {
    id: Option<String>,
    image: Option<(ImageId, f32)>,
    frames: Option<mpsc::Receiver<Frame>>,
    next: Option<Instant>,
}
impl Slot {
    fn clear(&mut self, ctx: &mut Context) {
        if let Some((old, _)) = self.image.take() {
            ctx.remove_image(old);
        }
    }
    fn tick(&mut self, ctx: &mut Context, id: Option<&str>, wall: bool, pause: bool) {
        if self.id.as_deref() != id {
            self.clear(ctx);
            self.id = id.map(str::to_owned);
            self.next = None;
            self.frames = id.and_then(path).map(|file| {
                let (tx, rx) = mpsc::sync_channel(1);
                std::thread::spawn(move || {
                    if let Some(bytes) = read(&file) {
                        decode(&bytes, wall, |frame| tx.send(frame).is_ok());
                    }
                });
                rx
            });
        }
        let Some(rx) = &self.frames else { return };
        if let Some(next) = self.next {
            if pause {
                return;
            }
            if let Some(wait) = next.checked_duration_since(Instant::now()) {
                ctx.request_repaint_after(wait);
                return;
            }
        }
        match rx.try_recv() {
            Ok(f) => {
                self.clear(ctx);
                self.image = Some((ctx.add_image(f.w, f.h, f.rgba), f.w as f32 / f.h as f32));
                self.next = f.delay.map(|t| Instant::now() + t);
                if let Some(t) = f.delay {
                    if !pause {
                        ctx.request_repaint_after(t);
                    }
                } else {
                    self.frames = None;
                }
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(16)),
            Err(_) => {
                self.frames = None;
                if self.image.is_none() {
                    ctx.toast(Some(Icon::Warning), tr("Could not read the saved picture"));
                }
            }
        }
    }
}

impl Desk {
    fn media_key(&self) -> String {
        format!(
            "{}:{}",
            self.extra.worn(),
            self.extra.color_theme().unwrap_or_default()
        )
    }
    fn set_visual(&mut self, key: String, target: Target, id: Option<String>) {
        let old = self
            .extra
            .theme_media
            .entry(key)
            .or_default()
            .set(target, id);
        self.save();
        if let Some(file) = old.as_deref().and_then(path) {
            let _ = std::fs::remove_file(file);
        }
    }
    pub fn visuals_tick(&mut self, ctx: &mut Context) {
        if let Some((key, target, rx)) = self.studio.upload.take() {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    self.studio.upload = Some((key, target, rx));
                    ctx.request_repaint_after(Duration::from_millis(80));
                }
                Ok(Some(Ok(id))) => {
                    self.set_visual(key, target, Some(id));
                    ctx.toast(Some(Icon::Check), tr("Picture saved"));
                }
                Ok(None) => (),
                _ => ctx.toast(Some(Icon::Warning), tr("Choose a valid image up to 32 MB")),
            }
        }
        if self.extra.theme_media.is_empty()
            && self.studio.wall.id.is_none()
            && self.studio.cover.id.is_none()
        {
            css::set_custom_wall(false);
            return;
        }
        let style = self.extra.theme_media.get(&self.media_key());
        let pause = ctx.theme.reduce_motion || style.is_some_and(|s| s.paused);
        self.studio.dim = style.and_then(|s| s.dim).unwrap_or(DIM).min(100) as f32 * 0.01;
        self.studio
            .wall
            .tick(ctx, style.and_then(|s| s.wall.as_deref()), true, pause);
        css::set_custom_wall(self.studio.wall.image.is_some());
        let uri = self
            .audio
            .now_playing
            .as_ref()
            .map(|t| t.uri.as_str())
            .unwrap_or_default();
        self.studio
            .cover
            .tick(ctx, style.and_then(|s| s.playing(uri)), false, pause);
    }
    pub fn draw_custom_wall(&self, ctx: &mut Context) -> bool {
        let Some((id, aspect)) = self.studio.wall.image else {
            return false;
        };
        let a = ctx.screen;
        let mut p = ctx.background();
        p.image(a, 0., id, picture::cover(aspect, a), Color::white(1.));
        p.fill(a, 0., Color::black(self.studio.dim));
        true
    }
    /// Resolve only the custom image that belongs to the currently selected theme
    /// and track and is ready to paint, not a pending or previously loaded slot.
    fn current_custom_cover(&self) -> Option<(ImageId, f32, CoverShape)> {
        let t = self.audio.now_playing.as_ref().filter(|t| t.narration.is_none())?;
        let style = self.extra.theme_media.get(&self.media_key())?;
        let selected = style.playing(&t.uri)?;
        let slot = &self.studio.cover;
        if slot.id.as_deref() != Some(selected) {
            return None;
        }
        let (id, aspect) = slot.image?;
        Some((id, aspect, style.playing_shape(&t.uri)))
    }
    pub(crate) fn custom_cover_aspect_in_lyrics(&self) -> Option<f32> {
        self.current_custom_cover().map(|(_, _, shape)| shape.aspect())
    }
    pub fn draw_custom_cover(&self, ui: &mut Ui, a: Rect) -> bool {
        let Some((id, aspect, _)) = self.current_custom_cover() else {
            return false;
        };
        ui.painter().image(
            a,
            cover_radius(a.width()),
            id,
            picture::cover(aspect, a),
            Color::white(1.),
        );
        true
    }
    fn target(&self) -> Option<Target> {
        match self.studio.tab {
            0 => Some(Target::Wall),
            1 => Some(Target::Cover),
            _ => self
                .audio
                .now_playing
                .as_ref()
                .filter(|t| t.narration.is_none() && !t.uri.is_empty())
                .map(|t| Target::Song(t.uri.clone())),
        }
    }
    pub fn choose_visual(&mut self, ctx: &mut Context, file: Option<PathBuf>) {
        if self.studio.upload.is_some() || (file.is_none() && !self.can_pick(ctx)) {
            return;
        }
        let Some(target) = self.target() else {
            ctx.toast(Some(Icon::Info), tr("Play a track to change its cover"));
            return;
        };
        self.pick_visual(ctx, file, target);
    }
    pub fn has_song_visual(&self, uri: &str) -> bool {
        self.extra
            .theme_media
            .get(&self.media_key())
            .is_some_and(|s| s.songs.contains_key(uri))
    }
    pub fn song_visual(&mut self, ctx: &mut Context, uri: String, reset: bool) {
        let target = Target::Song(uri);
        if reset {
            self.set_visual(self.media_key(), target, None);
        } else if self.studio.upload.is_none() && self.can_pick(ctx) {
            self.pick_visual(ctx, None, target);
        }
    }
    fn pick_visual(&mut self, ctx: &mut Context, file: Option<PathBuf>, target: Target) {
        let wall = matches!(target, Target::Wall);
        let (tx, rx) = mpsc::channel();
        self.studio.upload = Some((self.media_key(), target, rx));
        std::thread::spawn(move || {
            let picked = file.or_else(|| native::pick_image().map(PathBuf::from));
            let _ = tx.send(picked.map(|p| store(&p, wall).ok_or(())));
        });
        ctx.request_repaint();
    }
    pub fn custom_visuals(&mut self, ui: &mut Ui) {
        section_title(ui, tr("Background and covers"));
        let tabs = [tr("Background"), tr("All tracks"), tr("This track")];
        ui.add(Segmented::new(&mut self.studio.tab, &tabs).width(ui.available_width().min(474.)));
        let Some(target) = self.target() else {
            ui.styled_text(
                tr("Play a track to change its cover"),
                TextStyle::new(14.).wrap(ui.available_width()),
                muted_color(),
            );
            return;
        };
        let key = self.media_key();
        let style = self.extra.theme_media.get(&key);
        let wall = matches!(target, Target::Wall);
        let selected = style.and_then(|s| s.get(&target));
        let has = selected.is_some();
        let dim = style.and_then(|s| s.dim);
        let paused = style.is_some_and(|s| s.paused);
        let shape = style.map_or(CoverShape::Square, |s| s.shape(&target));
        let caption = match &target {
            Target::Wall => tr("Window background").to_owned(),
            Target::Cover => tr("Default player cover").to_owned(),
            Target::Song(_) => {
                let t = self.audio.now_playing.as_ref().unwrap();
                format!("{} · {}", t.title, t.artist_names)
            }
        };
        let slot = if wall {
            &self.studio.wall
        } else {
            &self.studio.cover
        };
        let area = row(ui, 70.);
        let preview = sub(area, 0., 3., if wall { 96. } else { 64. }, 64.);
        let offset = preview.width() + 14.;
        if let Some((id, aspect)) = slot.image.filter(|_| has && slot.id.as_deref() == selected) {
            ui.painter().image(
                preview,
                10.,
                id,
                picture::cover(aspect, preview),
                Color::white(1.),
            );
        } else {
            ui.painter().fill(preview, 10., Color::white(0.08));
            ui.painter().icon(
                preview.center(),
                23.,
                if has { Icon::Check } else { Icon::Plus },
                muted_color(),
            );
        }
        let avail = area.width() - offset;
        text(
            ui,
            sub(area, offset, 0., avail, 26.),
            &caption,
            15.,
            Weight::Medium,
            text_color(),
        );
        let button = sub(area, offset, 31., (avail - 42.).clamp(90., 184.), 36.);
        let label = if self.studio.upload.is_some() {
            tr("Loading…")
        } else if has {
            tr("Replace picture")
        } else {
            tr("Choose picture")
        };
        if pill(ui, "visual-pick", button, label, Some(Icon::Folder), false)
            || hit(ui, "visual-preview", preview, label).0.clicked()
        {
            self.choose_visual(ui.ctx, None)
        }
        let clear = has
            && icon(
                ui,
                "visual-clear",
                sub(area, offset + button.width() + 4., 31., 36., 36.),
                Icon::Undo,
                tr("Reset picture"),
                false,
            );
        if clear {
            self.set_visual(key.clone(), target.clone(), None);
        }
        if !wall && has && !clear {
            let label = tr("Cover shape in lyrics");
            let width = (ui.available_width() * 0.48).min(220.);
            let b = library::setting_row(ui, label, width);
            let labels = ["1:1", "4:5", "9:16"];
            let mut at = CoverShape::ALL.iter().position(|&s| s == shape).unwrap_or(0);
            if ui.in_rect("visual-cover-shape", b, |ui| {
                ui.add(Segmented::new(&mut at, &labels).width(b.width()))
            }).changed() {
                self.extra.theme_media.entry(key.clone()).or_default().set_shape(&target, CoverShape::ALL[at]);
                self.save();
            }
        }
        let hint = if self.studio.tab == 1 {
            tr("Individual track covers take priority.")
        } else {
            tr("Drop a GIF, PNG, JPG or WebP here · up to 32 MB")
        };
        ui.styled_text(
            hint,
            TextStyle::new(13.).wrap(ui.available_width()),
            muted_color(),
        );
        if wall && has {
            let label = tr("Background dimming");
            let b = library::setting_row(ui, label, (ui.available_width() * 0.54).min(280.));
            let (value, save) = library::slider_in(
                ui,
                b,
                "wall-dim",
                label,
                dim.unwrap_or(DIM) as f32,
                0. ..=100.,
                "%",
                dim.is_some(),
            );
            if let Some(value) = value {
                self.extra.theme_media.entry(key.clone()).or_default().dim = value.map(|v| v as u8);
            }
            if save {
                self.save();
            }
        }
        if has {
            let label = tr("Animate GIFs in this theme");
            let a = library::setting_row(ui, label, 52.);
            if library::toggle_in(ui, a, label, !paused) {
                self.extra.theme_media.entry(key).or_default().paused = !paused;
                self.save();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn track_overrides_survive_restart_and_reset_to_general_cover() {
        let mut s = Style::default();
        s.set(Target::Cover, Some("general".into()));
        s.set(Target::Song("a".into()), Some("override".into()));
        let mut s: Style = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.playing("a"), Some("override"));
        assert_eq!(s.playing("b"), Some("general"));
        s.set(Target::Song("a".into()), None);
        assert_eq!(s.playing("a"), Some("general"));
        assert!(path("../session.json").is_none());
        assert!(decode(b"invalid", true, |_| true).is_none());
    }
    #[test]
    fn cover_shapes_are_per_theme_target_sparse_and_backward_compatible() {
        let mut style: Style = serde_json::from_str(r#"{"cover":"general","songs":{"a":"original"}}"#).unwrap();
        let song = Target::Song("a".into());
        assert_eq!(style.playing_shape("a"), CoverShape::Square);
        assert_eq!(style.playing_shape("b"), CoverShape::Square);
        style.set_shape(&Target::Cover, CoverShape::FourFive);
        style.set_shape(&song, CoverShape::NineSixteen);
        style.set_shape(&Target::Song("absent".into()), CoverShape::FourFive);
        assert!(!style.song_shapes.contains_key("absent"));
        let mut style: Style = serde_json::from_str(&serde_json::to_string(&style).unwrap()).unwrap();
        assert_eq!(style.playing_shape("a"), CoverShape::NineSixteen);
        assert_eq!(style.playing_shape("b"), CoverShape::FourFive);
        style.set(song.clone(), Some("replacement".into()));
        assert_eq!(style.playing_shape("a"), CoverShape::NineSixteen);
        style.set(song.clone(), None);
        assert!(!style.song_shapes.contains_key("a"));
        assert_eq!(style.playing("a"), Some("general"));
        assert_eq!(style.playing_shape("a"), CoverShape::FourFive);
        style.set(song.clone(), Some("new picture".into()));
        assert_eq!(style.playing_shape("a"), CoverShape::Square);
        style.set_shape(&song, CoverShape::FourFive);
        style.set_shape(&song, CoverShape::Square);
        assert!(style.song_shapes.is_empty());
        style.set(Target::Cover, None);
        assert_eq!(style.playing("b"), None);
        assert_eq!(style.cover_shape, CoverShape::Square);
        let json = serde_json::to_value(&style).unwrap();
        assert!(json.get("cover_shape").is_none() && json.get("song_shapes").is_none());
    }

    #[test]
    fn gif_frames_advance_loop_and_stop() {
        let mut data = Vec::new();
        {
            let mut enc = image::codecs::gif::GifEncoder::new(&mut data);
            for c in [0, 255] {
                enc.encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                    2,
                    2,
                    image::Rgba([c, 0, 0, 255]),
                )))
                .unwrap();
            }
        }
        let mut seen = Vec::new();
        decode(&data, true, |f| {
            seen.push(f.rgba[0]);
            seen.len() < 3
        })
        .unwrap();
        assert_eq!(seen, [0, 255, 0]);
    }
}

#[cfg(all(test, feature = "lab"))]
impl Studio {
    pub fn loaded_for_test(&self, tab: usize) -> bool {
        let slot = if tab == 0 { &self.wall } else { &self.cover };
        slot.image.is_some() && self.upload.is_none()
    }
}
