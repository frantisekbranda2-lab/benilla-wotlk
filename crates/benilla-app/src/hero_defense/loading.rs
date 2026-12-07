//! Hero Defense: vlastni nacitaci obrazovka. Obrazek `<HD_ASSETS>/ui/loading.png` (v repu core
//! `core/assets/ui/loading.png`) se kresli pres puvodni loading screen ([`crate::loading_screen`])
//! vzdy, kdyz ten ukazuje obrazek mapy a ukazatel prubehu (vstup do sveta, teleport na jinou
//! mapu). Prepravy (mapa trasy) a cerny prechod zustavaji puvodni.
//!
//! Obrazek se oknu prizpusobi bez deformace ([`place`]): postavy, jmenovky a ukazatel prubehu
//! ([`SAFE_X`] a cela vyska) jsou videt vzdy, oriznout se smi jen krajina po stranach. V okne
//! sirsim nez obrazek (prohlizec, ultrasiroky monitor) nebo vyssim zbyde misto: to vyplni rozmazana
//! ztmavena kopie obrazku. V obrazku je namalovany ukazatel prubehu: pres jeho vnitrek ([`BAR`],
//! v pixelech obrazku) se polozi tmavy zlab a modra vypln podle skutecneho prubehu. Kdyz se obrazek
//! nenacte, zustane puvodni loading screen.
//!
//! Bevy v klientu PNG nenacita (bez funkce `png`), obrazek dekoduje knihovna `image`.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Vnitrek namalovaneho ukazatele prubehu v pixelech obrazku: vlevo, nahore, vpravo, dole.
const BAR: [f32; 4] = [344.0, 773.0, 1191.0, 806.0];

/// Co z obrazku musi byt videt na sirku (pixely obrazku, soumerne kolem stredu): od cipu plaste
/// rytire a leveho lva ukazatele po praveho lva. Na vysku je to cely obrazek (hlava rytire je
/// u horniho okraje, ukazatel u dolniho).
const SAFE_X: [f32; 2] = [200.0, 1336.0];

/// Sirka zmenseniny, ze ktere je rozmazane pozadi kolem obrazku.
const BACKDROP_WIDTH: u32 = 192;

/// Meritko a levy horni roh obrazku `size` v okne `w` x `h`. Vraci (obrazek, pozadi): obrazek
/// okno vyplni, dokud se do nej vejde [`SAFE_X`] a cela vyska, jinak se zmensi a necha okraje;
/// pozadi vyplni okno vzdy (presah na stred).
fn place(size: Vec2, w: f32, h: f32) -> ((f32, Vec2), (f32, Vec2)) {
    let centered = |s: f32| (s, Vec2::new((w - size.x * s) / 2.0, (h - size.y * s) / 2.0));
    let cover = (w / size.x).max(h / size.y);
    let fit = (w / (SAFE_X[1] - SAFE_X[0])).min(h / size.y);
    (centered(cover.min(fit)), centered(cover))
}

#[derive(Resource)]
struct HdLoading {
    size: Vec2,
}

#[derive(Component)]
struct HdLoadingRoot;

#[derive(Component)]
struct HdLoadingBackdrop;

#[derive(Component)]
struct HdLoadingImage;

#[derive(Component)]
struct HdLoadingTrough;

#[derive(Component)]
struct HdLoadingFill;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, update);
}

fn assets_dir() -> std::path::PathBuf {
    crate::webenv::var("HD_ASSETS")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("hd_assets"))))
        .unwrap_or_else(|| "hd_assets".into())
}

fn load_png(path: &std::path::Path) -> Option<image::RgbaImage> {
    let bytes = benilla_formats::web::read_loose(path).ok()?;
    Some(image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?.to_rgba8())
}

fn texture(img: image::RgbaImage) -> Image {
    let (w, h) = img.dimensions();
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        img.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Rozmazana zmensenina obrazku: roztazena pres cele okno dava mekke pozadi v barvach obrazku.
fn backdrop(img: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let height = (BACKDROP_WIDTH * h / w.max(1)).max(1);
    let small = image::imageops::resize(img, BACKDROP_WIDTH, height, image::imageops::FilterType::Triangle);
    image::imageops::blur(&small, 5.0)
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let path = assets_dir().join("ui").join("loading.png");
    let Some(image) = load_png(&path) else {
        info!("hero defense: nacitaci obrazovka {} nenalezena, zustava puvodni", path.display());
        return;
    };
    let size = Vec2::new(image.width() as f32, image.height() as f32);
    let blurred = images.add(texture(backdrop(&image)));
    let handle = images.add(texture(image));
    commands.insert_resource(HdLoading { size });
    let abs = || Node { position_type: PositionType::Absolute, ..default() };
    commands
        .spawn((
            HdLoadingRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            // Nad puvodni nacitaci obrazovkou (1000), pod prechodem obrazovky (1050).
            GlobalZIndex(1001),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                HdLoadingBackdrop,
                abs(),
                ImageNode {
                    image: blurred,
                    image_mode: NodeImageMode::Stretch,
                    // Ztmavene, at obrazek uprostred vynikne.
                    color: Color::srgb(0.6, 0.6, 0.6),
                    ..default()
                },
            ));
            root.spawn((
                HdLoadingImage,
                abs(),
                ImageNode { image: handle, image_mode: NodeImageMode::Stretch, ..default() },
                // Mekky stin na prechodu do pozadi; kdyz obrazek okno vyplni, je mimo nej.
                BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.85), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(40.0)),
            ));
            root.spawn((HdLoadingTrough, abs(), BackgroundColor(Color::srgb(0.02, 0.03, 0.06))));
            root.spawn((
                HdLoadingFill,
                abs(),
                BackgroundGradient::from(LinearGradient::to_bottom(vec![
                    ColorStop::percent(Color::srgb(0.35, 0.65, 1.0), 0.0),
                    ColorStop::percent(Color::srgb(0.1, 0.35, 0.95), 55.0),
                    ColorStop::percent(Color::srgb(0.05, 0.2, 0.7), 100.0),
                ])),
                BoxShadow::new(Color::srgba(0.3, 0.6, 1.0, 0.6), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(8.0)),
            ));
        });
}

#[allow(clippy::type_complexity)]
fn update(
    hd: Option<Res<HdLoading>>,
    screen: Option<Res<crate::loading_screen::LoadingScreen>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut root: Query<&mut Visibility, With<HdLoadingRoot>>,
    mut nodes: Query<
        (&mut Node, Has<HdLoadingBackdrop>, Has<HdLoadingImage>, Has<HdLoadingFill>),
        Or<(With<HdLoadingBackdrop>, With<HdLoadingImage>, With<HdLoadingTrough>, With<HdLoadingFill>)>,
    >,
) {
    let (Some(hd), Some(screen), Ok(mut vis)) = (hd, screen, root.single_mut()) else {
        return;
    };
    let Some(progress) = screen.hd_overlay() else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        return;
    };
    if *vis != Visibility::Visible {
        *vis = Visibility::Visible;
    }
    let Some(window) = windows.iter().next() else {
        return;
    };
    let ((s, at), (back_s, back_at)) = place(hd.size, window.width(), window.height());
    for (mut node, back, image, fill) in &mut nodes {
        let (l, t, width, height) = if back {
            (back_at.x, back_at.y, hd.size.x * back_s, hd.size.y * back_s)
        } else if image {
            (at.x, at.y, hd.size.x * s, hd.size.y * s)
        } else {
            let full = (BAR[2] - BAR[0]) * s;
            let width = if fill { full * progress.clamp(0.0, 1.0) } else { full };
            (at.x + BAR[0] * s, at.y + BAR[1] * s, width, (BAR[3] - BAR[1]) * s)
        };
        let (l, t, width, height) = (Val::Px(l), Val::Px(t), Val::Px(width), Val::Px(height));
        if node.left != l || node.top != t || node.width != width || node.height != height {
            node.left = l;
            node.top = t;
            node.width = width;
            node.height = height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(1536.0, 864.0);

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    /// Kraje toho, co musi byt videt, v pixelech okna: vlevo, nahore, vpravo, dole.
    fn safe(w: f32, h: f32) -> [f32; 4] {
        let ((s, at), _) = place(SIZE, w, h);
        [at.x + SAFE_X[0] * s, at.y, at.x + SAFE_X[1] * s, at.y + SIZE.y * s]
    }

    #[test]
    fn okno_v_pomeru_obrazku_vyplni_cely() {
        let ((s, at), (back_s, back_at)) = place(SIZE, 1920.0, 1080.0);
        assert!(near(s, 1.25) && near(at.x, 0.0) && near(at.y, 0.0), "{s} {at}");
        assert!(near(back_s, 1.25) && near(back_at.x, 0.0) && near(back_at.y, 0.0));
    }

    #[test]
    fn dulezita_cast_je_videt_v_kazdem_okne() {
        for (w, h) in [(1917.0, 915.0), (2560.0, 1080.0), (3440.0, 1440.0), (1024.0, 768.0), (1280.0, 1024.0), (900.0, 1000.0), (400.0, 800.0)] {
            let [l, t, r, b] = safe(w, h);
            assert!(l > -0.01 && t > -0.01 && r < w + 0.01 && b < h + 0.01, "{w}x{h}: {l} {t} {r} {b}");
        }
    }

    #[test]
    fn sirsi_okno_nechava_obrazek_cely_a_okraje_pozadi() {
        // Okno prohlizece na monitoru 1920x1080: obrazek na celou vysku, po stranach pozadi.
        let ((s, at), (back_s, back_at)) = place(SIZE, 1917.0, 915.0);
        assert!(near(s, 915.0 / 864.0) && near(at.y, 0.0), "{s} {at}");
        assert!(near(at.x, (1917.0 - 1536.0 * s) / 2.0) && at.x > 100.0, "{at}");
        // Pozadi okno vyplni: zadny jeho okraj neni uvnitr okna.
        assert!(back_at.x < 0.01 && back_at.y < 0.01, "{back_at}");
        assert!(back_at.x + SIZE.x * back_s > 1916.99 && back_at.y + SIZE.y * back_s > 914.99);
    }

    #[test]
    fn uzsi_okno_orizne_jen_krajinu_po_stranach() {
        // 4:3: obrazek na celou vysku bez okraju, presah po stranach.
        let ((s, at), _) = place(SIZE, 1024.0, 768.0);
        assert!(near(s, 768.0 / 864.0) && near(at.y, 0.0) && at.x < 0.0, "{s} {at}");
        // Na vysku: dulezita cast presne na sirku okna, pozadi nahore a dole.
        let ((s, at), _) = place(SIZE, 900.0, 1000.0);
        assert!(near(s, 900.0 / (SAFE_X[1] - SAFE_X[0])) && at.y > 100.0, "{s} {at}");
    }
}
