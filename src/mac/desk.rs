//! Lyrics on the desktop, between the wallpaper and the icons.
//! The shapes come from `nox::desk`. A display link asks for each frame, only while
//! the music plays and the desktop is in sight. Nothing is ever read from the screen.
use super::*;
use nox::{
    activity::Track,
    desk::{Back, Cast, Face, Fill, Glyph, Item, P, Scene, Seg, Song, Style, Type, lerp, scene},
    lyrics::{Lyrics, Words},
};
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_core_text::*;
use std::{
    collections::HashMap,
    ptr::{NonNull, null, null_mut},
    rc::Rc,
};
use surface::{frame, number_animation};

/// Time to appear and to leave.
const FADE: f64 = 0.45;
/// Side of an emoji before it is magnified.
const DOTS: usize = 26;
/// Fonts are read at this size, then scaled.
const EM: f64 = 100.;

define_class!(
    // SAFETY: NSView's main-thread requirement is preserved.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Easel;
    unsafe impl NSObjectProtocol for Easel {}
    impl Easel {
        #[unsafe(method(noxFrame:))]
        fn due(&self, link: &CADisplayLink) {
            controller::with_owner(|d| d.desk_frame(self, link.targetTimestamp()))
        }
        /// Windows cover the desktop, or leave it.
        #[unsafe(method(noxSight:))]
        fn sight(&self, _note: &NSNotification) {
            controller::with_owner(|d| {
                for wall in &*d.ivars().desk.walls.borrow() {
                    wall.pace()
                }
            })
        }
    }
);

/// What the shapes were made from.
#[derive(PartialEq)]
struct Source {
    name: String,
    artist: String,
    duration: u64,
    lyrics: Option<Lyrics>,
}
#[derive(Default)]
pub(super) struct Desk {
    /// Asked by the user. Off again each time Nox opens.
    pub(super) on: Cell<bool>,
    style: Cell<Option<Style>>,
    still: Cell<bool>,
    walls: RefCell<Vec<Wall>>,
    /// End of the exit, while the lyrics leave.
    gone: Cell<Option<u64>>,
    source: RefCell<Option<Source>>,
    song: RefCell<Song>,
    /// Last frame and its place in the song, in seconds.
    clock: Cell<Option<(f64, f64)>>,
    fonts: RefCell<Fonts>,
    marks: RefCell<Marks>,
    #[cfg(feature = "gallery")]
    pub(super) frames: Cell<u32>,
}
impl Desk {
    pub(super) fn style(&self) -> Style {
        self.style.get().unwrap_or_else(|| {
            let kept = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("Look"));
            let style = kept.and_then(|name| Style::from_name(&name.to_string()));
            let style = style.unwrap_or_default();
            self.style.set(Some(style));
            style
        })
    }
    #[cfg(feature = "gallery")]
    pub(super) fn standing(&self) -> usize {
        self.walls.borrow().len()
    }
    /// Players answer now and then, and round their position. Frames need an even clock.
    fn time(&self, stamp: f64, real: f64, playing: bool) -> f64 {
        let at = match self.clock.get() {
            Some((last, at)) if playing => {
                let step = (stamp - last).max(0.);
                let at = at + step;
                if (real - at).abs() > 0.35 {
                    real
                } else {
                    at + (real - at) * (step * 2.).min(1.)
                }
            }
            _ => real,
        };
        self.clock.set(Some((stamp, at)));
        at
    }
    fn clear(&self) {
        for wall in self.walls.take() {
            wall.close()
        }
        self.gone.set(None);
        self.clock.set(None);
        self.source.take();
    }
}

/// One screen.
struct Wall {
    window: Retained<NSWindow>,
    view: Retained<Easel>,
    link: Retained<CADisplayLink>,
    size: NSSize,
    scale: f64,
    root: Retained<CALayer>,
    back: Retained<CAGradientLayer>,
    blobs: RefCell<Vec<Retained<CAGradientLayer>>>,
    cover: Retained<CALayer>,
    /// Darkness over the cover.
    shade: Retained<CALayer>,
    front: Retained<CALayer>,
    parts: RefCell<Vec<Part>>,
    last: RefCell<Option<Scene>>,
}
impl Wall {
    fn new(mtm: MainThreadMarker, screen: &NSScreen) -> Self {
        let place = screen.frame();
        // SAFETY: standard initializer, one window for each wall.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                place,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the owner keeps the window for its whole lifetime.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(false);
        window.setMovable(false);
        window.setCanHide(false);
        window.setIgnoresMouseEvents(true);
        window.setExcludedFromWindowsMenu(true);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // Over the wallpaper, under the icons and the widgets.
        let level = CGWindowLevelForKey(CGWindowLevelKey::DesktopWindowLevelKey);
        window.setLevel(level as isize + 1);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenNone,
        );
        window.setTitle(ns_string!("Nox lyrics"));
        let all = frame(0., 0., place.size.width, place.size.height);
        // SAFETY: Standard designated initializer, no added instance variables.
        let view: Retained<Easel> = unsafe { msg_send![Easel::alloc(mtm), initWithFrame: all] };
        let scale = screen.backingScaleFactor();
        let layer = || {
            let layer = CALayer::layer();
            layer.setFrame(all);
            layer
        };
        let (root, cover, shade, front) = (layer(), layer(), layer(), layer());
        let back = CAGradientLayer::layer();
        back.setFrame(all);
        root.setMasksToBounds(true);
        root.setOpacity(0.);
        shade.setBackgroundColor(Some(&tint(0, 1.)));
        for part in [&**back, &*cover, &*shade, &*front] {
            root.addSublayer(part)
        }
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        // SAFETY: the view implements the selector. `close` ends the link, which holds the view.
        let link = unsafe { view.displayLinkWithTarget_selector(&view, sel!(noxFrame:)) };
        let fps = if settings::on("SavePower") { 30. } else { 60. };
        link.setPreferredFrameRateRange(CAFrameRateRange {
            minimum: 30.,
            maximum: fps,
            preferred: fps,
        });
        link.setPaused(true);
        // SAFETY: main run loop, common modes: menus do not stop the music.
        unsafe {
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &view,
                sel!(noxSight:),
                Some(NSWindowDidChangeOcclusionStateNotification),
                Some(&window),
            )
        }
        Self {
            window,
            view,
            link,
            size: place.size,
            scale,
            root,
            back,
            blobs: RefCell::default(),
            cover,
            shade,
            front,
            parts: RefCell::default(),
            last: RefCell::default(),
        }
    }
    /// No frame is drawn for a desktop nobody sees.
    fn pace(&self) {
        let seen = self.window.occlusionState();
        let seen = seen.contains(NSWindowOcclusionState::Visible);
        self.link.setPaused(!seen)
    }
    fn fade(&self, to: f64) {
        // SAFETY: presentation snapshots are read on the main thread only.
        let now = unsafe { self.root.presentationLayer() };
        let from = now.map_or(self.root.opacity(), |p| p.opacity());
        player::still(|| self.root.setOpacity(to as f32));
        number_animation(&self.root, ns_string!("opacity"), f64::from(from), to, FADE)
    }
    fn close(&self) {
        // SAFETY: same observer as in `new`.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(&self.view) };
        self.link.invalidate();
        self.window.orderOut(None);
    }
    fn paint(&self, scene: Scene, marks: &mut Marks, picture: Option<&CGImage>) {
        let mut last = self.last.borrow_mut();
        let was = last.as_ref();
        let h = self.size.height;
        player::still(|| {
            self.behind(&scene.back, was.map(|s| &s.back), picture);
            if was.map(|s| s.cast) != Some(scene.cast) {
                self.shadow(scene.cast)
            }
            let mut parts = self.parts.borrow_mut();
            for (k, item) in scene.items.iter().enumerate() {
                if k == parts.len() {
                    let part = Part::new(self.scale);
                    self.front.addSublayer(&part.layer);
                    parts.push(part)
                }
                parts[k].show(item, was.and_then(|s| s.items.get(k)), h, marks)
            }
            for part in parts.iter().skip(scene.items.len()) {
                part.layer.setHidden(true)
            }
        });
        *last = Some(scene)
    }
    fn behind(&self, now: &Back, was: Option<&Back>, picture: Option<&CGImage>) {
        let (w, h) = (self.size.width, self.size.height);
        let flip = |p: P| NSPoint::new(p.0 / w, 1. - p.1 / h);
        let cover = now.cover.zip(picture);
        self.cover.setHidden(cover.is_none());
        self.shade.setHidden(cover.is_none());
        if let Some(((zoom, shift, dark), picture)) = cover {
            let side = w.max(h) * zoom;
            self.cover.setFrame(frame(
                (w - side) / 2. + shift.0 * w,
                (h - side) / 2. - shift.1 * h,
                side,
                side,
            ));
            self.shade.setOpacity(dark as f32);
            // SAFETY: a CGImage is a documented value of this property.
            unsafe {
                let old = self.cover.contents();
                if !old.is_some_and(|o| std::ptr::addr_eq(&*o, picture)) {
                    self.cover.setContents(Some(picture.as_ref()))
                }
            }
        }
        if was.is_none_or(|b| (b.from, b.to, &b.stops) != (now.from, now.to, &now.stops)) {
            self.back.setStartPoint(flip(now.from));
            self.back.setEndPoint(flip(now.to));
            ramp(
                &self.back,
                now.stops.iter().map(|(at, color)| (*at, *color, 1.)),
            )
        }
        let mut blobs = self.blobs.borrow_mut();
        for (k, blob) in now.blobs.iter().enumerate() {
            if k == blobs.len() {
                let layer = CAGradientLayer::layer();
                // SAFETY: constant supplied by QuartzCore.
                layer.setType(unsafe { kCAGradientLayerRadial });
                layer.setStartPoint(NSPoint::new(0.5, 0.5));
                layer.setEndPoint(NSPoint::new(1., 1.));
                self.root.insertSublayer_below(&layer, Some(&self.cover));
                blobs.push(layer)
            }
            let old = was.and_then(|b| b.blobs.get(k));
            let ((x, y), (a, b)) = (blob.at, blob.size);
            blobs[k].setHidden(false);
            blobs[k].setFrame(frame(x - a, h - y - b, a * 2., b * 2.));
            if old.is_none_or(|o| (o.color, o.alpha) != (blob.color, blob.alpha)) {
                ramp(
                    &blobs[k],
                    (0..=8).map(|i| {
                        let x = f64::from(i) / 8.;
                        (x, blob.color, blob.alpha * (1. - x * x * (3. - 2. * x)))
                    }),
                )
            }
        }
        for layer in blobs.iter().skip(now.blobs.len()) {
            layer.setHidden(true)
        }
    }
    fn shadow(&self, cast: Option<Cast>) {
        let Some(cast) = cast else {
            return self.front.setShadowOpacity(0.);
        };
        self.front.setShadowColor(Some(&tint(cast.color, 1.)));
        self.front.setShadowOpacity(cast.alpha as f32);
        self.front.setShadowRadius(cast.radius * 0.8);
        let drop = NSSize::new(cast.drop.0, -cast.drop.1);
        self.front.setShadowOffset(drop);
    }
}
fn tint(color: u32, alpha: f64) -> CFRetained<CGColor> {
    let part = |shift: u32| f64::from(color >> shift & 255) / 255.;
    CGColor::new_srgb(part(16), part(8), part(0), alpha)
}
/// Colours along a gradient: place, colour, opacity.
fn ramp(layer: &CAGradientLayer, stops: impl Iterator<Item = (f64, u32, f64)>) {
    let (places, colors): (Vec<_>, Vec<_>) = stops
        .map(|(at, color, alpha)| (NSNumber::numberWithDouble(at), tint(color, alpha)))
        .unzip();
    let colors: Vec<&AnyObject> = colors.iter().map(|c| (**c).as_ref()).collect();
    // SAFETY: the array holds CGColor objects, as documented for this property.
    unsafe { layer.setColors(Some(&NSArray::from_slice(&colors))) };
    layer.setLocations(Some(&NSArray::from_retained_slice(&places)));
}

/// One item of a scene. Layers stay from frame to frame, only what changed is set.
struct Part {
    layer: Retained<CAShapeLayer>,
    /// Two colours seen through the shape.
    fade: Option<(Retained<CAGradientLayer>, Retained<CAShapeLayer>)>,
    scale: f64,
}
impl Part {
    fn new(scale: f64) -> Self {
        let layer = CAShapeLayer::layer();
        layer.setContentsScale(scale);
        // SAFETY: constants supplied by QuartzCore.
        unsafe {
            layer.setLineCap(kCALineCapRound);
            layer.setLineJoin(kCALineJoinRound);
            // Emojis keep their square dots.
            layer.setMagnificationFilter(kCAFilterNearest);
        }
        Self {
            layer,
            fade: None,
            scale,
        }
    }
    fn show(&mut self, item: &Item, was: Option<&Item>, h: f64, marks: &mut Marks) {
        if was == Some(item) {
            return;
        }
        let layer = &self.layer;
        layer.setHidden(false);
        match item {
            Item::Shape(new) => {
                let old = match was {
                    Some(Item::Shape(old)) => Some(old),
                    _ => {
                        // A sticker may have been here.
                        // SAFETY: nil is a documented value of this property.
                        unsafe { layer.setContents(None) };
                        layer.setAffineTransform(turned(0.));
                        layer.setFrame(frame(0., 0., 0., 0.));
                        None
                    }
                };
                if old.is_none_or(|o| o.alpha != new.alpha) {
                    layer.setOpacity(new.alpha as f32)
                }
                let path = drawn(&new.path, h);
                if let Some(Fill::Fade(from, a, to, b)) = new.fill {
                    layer.setPath(None);
                    let scale = self.scale;
                    let (light, mask) = self.fade.get_or_insert_with(|| {
                        let (light, mask) = (CAGradientLayer::layer(), CAShapeLayer::layer());
                        mask.setContentsScale(scale);
                        // SAFETY: the mask belongs only to this layer.
                        unsafe { light.setMask(Some(&mask)) };
                        layer.addSublayer(&light);
                        (light, mask)
                    });
                    // Same coordinates inside as outside: the mask needs no shift.
                    let NSRect { origin, size } = CGPath::bounding_box(Some(&path));
                    let (w, tall) = (size.width.max(1.), size.height.max(1.));
                    light.setBounds(frame(origin.x, origin.y, w, tall));
                    light.setPosition(NSPoint::new(origin.x + w / 2., origin.y + tall / 2.));
                    let unit =
                        |p: P| NSPoint::new((p.0 - origin.x) / w, (h - p.1 - origin.y) / tall);
                    light.setStartPoint(unit(from));
                    light.setEndPoint(unit(to));
                    ramp(light, [(0., a, 1.), (1., b, 1.)].into_iter());
                    light.setHidden(false);
                    mask.setPath(Some(&path));
                    return;
                }
                if let Some((light, _)) = &self.fade {
                    light.setHidden(true)
                }
                layer.setPath(Some(&path));
                if old.is_none_or(|o| (o.fill, o.line) != (new.fill, new.line)) {
                    let fill = match new.fill {
                        Some(Fill::Flat(color)) => Some(tint(color, 1.)),
                        _ => None,
                    };
                    layer.setFillColor(fill.as_deref());
                    let line = new.line.map(|(color, _)| tint(color, 1.));
                    layer.setStrokeColor(line.as_deref());
                    layer.setLineWidth(new.line.map_or(0., |(_, thick)| thick));
                }
            }
            Item::Sticker(new) => {
                if let Some((light, _)) = &self.fade {
                    light.setHidden(true)
                }
                layer.setPath(None);
                layer.setOpacity(new.alpha as f32);
                layer.setBounds(frame(0., 0., new.size, new.size));
                layer.setPosition(NSPoint::new(new.at.0, h - new.at.1));
                layer.setAffineTransform(turned(-new.turn.to_radians()));
                let image = marks.image(new.mark);
                // SAFETY: a CGImage is a documented value of this property.
                unsafe { layer.setContents(image.as_ref().map(|i| (**i).as_ref())) };
            }
        }
    }
}
fn turned(angle: f64) -> CGAffineTransform {
    let (b, a) = angle.sin_cos();
    CGAffineTransform {
        a,
        b,
        c: -b,
        d: a,
        tx: 0.,
        ty: 0.,
    }
}
/// The scene grows downwards, layers grow upwards.
fn drawn(path: &[Seg], h: f64) -> CFRetained<CGMutablePath> {
    let out = CGMutablePath::new();
    let p = Some(&*out);
    // SAFETY: the path is live and exclusive here. Null means identity transform.
    unsafe {
        for seg in path {
            match *seg {
                Seg::Move((x, y)) => CGMutablePath::move_to_point(p, null(), x, h - y),
                Seg::Line((x, y)) => CGMutablePath::add_line_to_point(p, null(), x, h - y),
                Seg::Cubic((a, b), (c, d), (x, y)) => {
                    CGMutablePath::add_curve_to_point(p, null(), a, h - b, c, h - d, x, h - y)
                }
                Seg::Close => CGMutablePath::close_subpath(p),
            }
        }
    }
    out
}

/// A line of text laid out by the system, with its fallback fonts.
fn line(text: &str, font: &CTFont) -> Option<CFRetained<CTLine>> {
    // SAFETY: the dictionary holds the documented type of its only key.
    unsafe {
        let look = CFDictionary::<CFString, CFType>::from_slices(
            &[kCTFontAttributeName],
            &[font.as_ref()],
        );
        let text = CFString::from_str(text);
        let text = CFAttributedString::new(None, Some(&text), Some(look.as_opaque()))?;
        Some(CTLine::with_attributed_string(&text))
    }
}
/// The outlines of the letters, kept for the next frames.
#[derive(Default)]
struct Fonts {
    faces: HashMap<Face, Retained<NSFont>>,
    kept: HashMap<Face, HashMap<String, Rc<[Glyph]>>>,
}
impl Fonts {
    fn face(face: Face) -> Retained<NSFont> {
        let names: &[&str] = match face {
            Face::Heavy => &[],
            Face::Serif => &["BodoniSvtyTwoITCTT-Bold", "Didot-Bold", "Times-Bold"],
            Face::Script => &["SnellRoundhand-Black", "SnellRoundhand-Bold"],
        };
        names
            .iter()
            .find_map(|n| NSFont::fontWithName_size(&NSString::from_str(n), EM))
            // SAFETY: constant supplied by AppKit.
            .unwrap_or_else(|| unsafe { NSFont::systemFontOfSize_weight(EM, NSFontWeightBlack) })
    }
}
/// AppKit and Core Text share the same fonts.
fn core(font: &NSFont) -> &CTFont {
    // SAFETY: NSFont and CTFont are toll-free bridged. The borrow keeps the font alive.
    unsafe { &*std::ptr::from_ref(font).cast::<CTFont>() }
}
impl Type for Fonts {
    fn shape(&mut self, face: Face, text: &str) -> Rc<[Glyph]> {
        let kept = self.kept.entry(face).or_default();
        if let Some(glyphs) = kept.get(text) {
            return glyphs.clone();
        }
        // More than any song needs.
        if kept.len() > 3000 {
            kept.clear()
        }
        let font = self.faces.entry(face).or_insert_with(|| Self::face(face));
        let glyphs: Rc<[Glyph]> = outlines(text, core(font)).into();
        kept.insert(text.to_owned(), glyphs.clone());
        glyphs
    }
}
fn outlines(text: &str, font: &CTFont) -> Vec<Glyph> {
    let mut out = Vec::new();
    let Some(line) = line(text, font) else {
        return out;
    };
    // SAFETY: a line gives an array of runs. Each buffer has one place per glyph.
    unsafe {
        let runs = line.glyph_runs();
        for k in 0..runs.count() {
            let Some(run) = runs.value_at_index(k).cast::<CTRun>().as_ref() else {
                continue;
            };
            let count = run.glyph_count().max(0) as usize;
            if count == 0 {
                continue;
            }
            // Letters missing from the font come from another one.
            let look = run.attributes();
            let own = look.value(std::ptr::from_ref(kCTFontAttributeName).cast());
            let font = own.cast::<CTFont>().as_ref().unwrap_or(font);
            let all = CFRange {
                location: 0,
                length: 0,
            };
            let mut glyphs = vec![0u16; count];
            let mut places = vec![CGPoint::default(); count];
            let mut sizes = vec![CGSize::default(); count];
            run.glyphs(all, NonNull::from(&mut glyphs[..]).cast());
            run.positions(all, NonNull::from(&mut places[..]).cast());
            run.advances(all, NonNull::from(&mut sizes[..]).cast());
            for ((glyph, at), size) in glyphs.into_iter().zip(places).zip(sizes) {
                let path = font.path_for_glyph(glyph, null());
                out.push(Glyph {
                    path: path.map(|p| steps(&p)).unwrap_or_default(),
                    x: at.x / EM,
                    w: size.width / EM,
                })
            }
        }
    }
    out
}
fn steps(path: &CGPath) -> Vec<Seg> {
    unsafe extern "C-unwind" fn step(out: *mut std::ffi::c_void, e: NonNull<CGPathElement>) {
        // SAFETY: called by `apply` below with its own vector and a live element.
        let (out, e) = unsafe { (&mut *out.cast::<Vec<Seg>>(), e.as_ref()) };
        // SAFETY: each kind has as many points as asked here.
        let p = |k: usize| unsafe {
            let p = *e.points.as_ptr().add(k);
            (p.x / EM, -p.y / EM)
        };
        let seg = match e.r#type {
            CGPathElementType::MoveToPoint => Seg::Move(p(0)),
            CGPathElementType::AddLineToPoint => Seg::Line(p(0)),
            CGPathElementType::AddQuadCurveToPoint => {
                let last = out.iter().rev().find_map(|s| s.end()).unwrap_or_default();
                let (pull, end) = (p(0), p(1));
                let near = |a: P| (lerp(a.0, pull.0, 2. / 3.), lerp(a.1, pull.1, 2. / 3.));
                Seg::Cubic(near(last), near(end), end)
            }
            CGPathElementType::AddCurveToPoint => Seg::Cubic(p(0), p(1), p(2)),
            CGPathElementType::CloseSubpath => Seg::Close,
            _ => return,
        };
        out.push(seg)
    }
    let mut out: Vec<Seg> = Vec::new();
    // SAFETY: the vector outlives the call, which only uses it through `step`.
    unsafe { CGPath::apply(Some(path), (&raw mut out).cast(), Some(step)) };
    out
}

/// Emojis as small pictures with hard edges.
#[derive(Default)]
struct Marks(HashMap<&'static str, Option<CFRetained<CGImage>>>);
impl Marks {
    fn image(&mut self, mark: &'static str) -> &Option<CFRetained<CGImage>> {
        self.0.entry(mark).or_insert_with(|| dots(mark))
    }
}
fn dots(mark: &str) -> Option<CFRetained<CGImage>> {
    let side = DOTS as f64;
    let space = CGColorSpace::new_device_rgb()?;
    // SAFETY: CoreGraphics allocates the rows. RGBA, 8 bits per channel.
    let ctx = unsafe {
        CGBitmapContextCreate(
            null_mut(),
            DOTS,
            DOTS,
            8,
            DOTS * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    let c = Some(&*ctx);
    let make = |size: f64| {
        let font = NSFont::fontWithName_size(ns_string!("AppleColorEmoji"), size)?;
        let line = line(mark, core(&font))?;
        // SAFETY: the line and the context are live.
        let rect = unsafe { line.image_bounds(c) };
        (rect.size.width > 0. && rect.size.height > 0.).then_some((line, rect))
    };
    let NSRect { size, .. } = make(side)?.1;
    let (line, rect) = make(side * side / size.width.max(size.height))?;
    CGContext::set_text_position(
        c,
        (side - rect.size.width) / 2. - rect.origin.x,
        (side - rect.size.height) / 2. - rect.origin.y,
    );
    // SAFETY: the line and the context are live.
    unsafe { line.draw(&ctx) };
    let data = CGBitmapContextGetData(c).cast::<u8>();
    if data.is_null() || CGBitmapContextGetBytesPerRow(c) != DOTS * 4 {
        return None;
    }
    // SAFETY: the live context owns DOTS rows of DOTS * 4 bytes, not aliased here.
    let pixels = unsafe { std::slice::from_raw_parts_mut(data, DOTS * DOTS * 4) };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        *pixel = if alpha > 110 {
            pixel.map(|v| (u32::from(v) * 255 / alpha).min(255) as u8)
        } else {
            [0; 4]
        }
    }
    CGBitmapContextCreateImage(c)
}

impl Delegate {
    /// The note of the music card, and the item of the menu.
    pub(super) fn desk(&self, on: bool) {
        let desk = &self.ivars().desk;
        let on = on && !settings::on("NoDesk");
        if desk.on.replace(on) != on {
            self.desk_item();
            // The large cover leaves after the picture that shows it.
            if on {
                self.sharpen()
            }
            self.verses()
        }
        self.pump()
    }
    pub(super) fn look(&self, style: Style) {
        // SAFETY: a string is a property list value.
        unsafe {
            NSUserDefaults::standardUserDefaults()
                .setObject_forKey(Some(&NSString::from_str(style.name())), ns_string!("Look"))
        }
        self.ivars().desk.style.set(Some(style));
        self.sharpen();
        self.pump()
    }
    pub(super) fn desk_item(&self) {
        let status = self.ivars().status.get();
        if let Some(menu) = status.and_then(|s| s.menu(self.mtm()))
            && let Some(item) = menu.itemWithTag(settings::DESK)
        {
            item.setState(self.ivars().desk.on.get() as isize);
            item.setHidden(settings::on("NoDesk"))
        }
    }
    /// Screens changed: walls of the old ones go at once, the others stay.
    pub(super) fn desk_moved(&self) {
        let desk = &self.ivars().desk;
        let same = {
            let (walls, screens) = (desk.walls.borrow(), self.used_screens());
            let still = walls
                .iter()
                .zip(&screens)
                .all(|(w, s)| w.window.frame() == s.frame() && w.scale == s.backingScaleFactor());
            still && walls.len() == screens.len()
        };
        if !same {
            desk.clear()
        }
    }
    /// Brings the lyrics or takes them away. Returns the delay before the next look, if any.
    pub(super) fn backdrop(&self, track: Option<&Track>, free: bool, t: u64) -> Option<u64> {
        let data = self.ivars();
        let desk = &data.desk;
        let Some(track) = track.filter(|n| n.playing && free && desk.on.get()) else {
            if desk.walls.borrow().is_empty() {
                if !desk.on.get() {
                    desk.fonts.take();
                    desk.marks.take();
                    self.sharpen()
                }
                return None;
            }
            let end = desk.gone.get().unwrap_or_else(|| {
                for wall in &*desk.walls.borrow() {
                    wall.fade(0.)
                }
                let end = t + (FADE * 1000.) as u64;
                desk.gone.set(Some(end));
                end
            });
            if t < end {
                return Some(end - t);
            }
            desk.clear();
            if !desk.on.get() {
                self.sharpen()
            }
            return None;
        };
        desk.still.set(motion_reduced());
        {
            let words = data.media.words.borrow();
            let lyrics = match &*words {
                Words::Found(l) => Some(l),
                _ => None,
            };
            let mut source = desk.source.borrow_mut();
            let same = source.as_ref().is_some_and(|s| {
                (&s.name, &s.artist, s.duration) == (&track.name, &track.artist, track.duration)
                    && s.lyrics.as_ref() == lyrics
            });
            if !same {
                desk.song.replace(Song::new(track, lyrics));
                *source = Some(Source {
                    name: track.name.clone(),
                    artist: track.artist.clone(),
                    duration: track.duration,
                    lyrics: lyrics.cloned(),
                })
            }
        }
        let back = desk.gone.take().is_some();
        if desk.walls.borrow().is_empty() {
            let mtm = self.mtm();
            let walls: Vec<_> = self
                .used_screens()
                .iter()
                .map(|s| Wall::new(mtm, s))
                .collect();
            desk.walls.replace(walls);
            for wall in &*desk.walls.borrow() {
                self.desk_draw(wall, CACurrentMediaTime());
                wall.window.orderFrontRegardless();
                wall.fade(1.);
                wall.pace()
            }
        } else if back {
            for wall in &*desk.walls.borrow() {
                wall.fade(1.)
            }
        }
        None
    }
    #[cfg(feature = "gallery")]
    pub(super) fn exercise_desk(&self) {
        let desk = &self.ivars().desk;
        for style in Style::ALL {
            self.look(style);
            self.desk(true);
            let walls = self.used_screens().len();
            assert_eq!(desk.standing(), walls);
            let before = desk.frames.get();
            for wall in &*desk.walls.borrow() {
                self.desk_draw(wall, CACurrentMediaTime() + 0.1);
                assert!(wall.last.borrow().is_some())
            }
            assert_eq!(desk.frames.get(), before + walls as u32);
        }
        self.desk(false);
        assert!(!desk.on.get() && desk.gone.get().is_some());
    }
    fn desk_frame(&self, view: &Easel, stamp: f64) {
        let walls = self.ivars().desk.walls.borrow();
        if let Some(wall) = walls.iter().find(|w| std::ptr::eq(&*w.view, view)) {
            self.desk_draw(wall, stamp)
        }
    }
    fn desk_draw(&self, wall: &Wall, stamp: f64) {
        let data = self.ivars();
        let desk = &data.desk;
        let (real, playing) = {
            let deck = data.deck.borrow();
            let Some(track) = &deck.track else { return };
            let now = controller::now();
            // Radio has no length.
            let at = if track.duration > 0 {
                track.at(now)
            } else {
                track.position + now.saturating_sub(track.sampled)
            };
            let playing = track.playing && (track.duration == 0 || at < track.duration);
            (at as f64 / 1000., playing)
        };
        let scene = scene(
            &desk.song.borrow(),
            desk.style(),
            desk.time(stamp, real, playing),
            wall.size.width,
            wall.size.height,
            desk.still.get(),
            &mut *desk.fonts.borrow_mut(),
        );
        let (large, small) = (data.media.large.borrow(), data.media.cover.borrow());
        let picture = large.as_deref().or(small.as_deref());
        wall.paint(scene, &mut desk.marks.borrow_mut(), picture);
        #[cfg(feature = "gallery")]
        desk.frames.set(desk.frames.get() + 1);
    }
}
