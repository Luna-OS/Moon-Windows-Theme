//! The user's picture in our programs: one chosen in Settings (%APPDATA%\MoonShell\avatar.png), else the picture of the Windows
//! account. Drawn as a disc. The program must have started GDI+.
use std::{cell::Cell, result::Result::Ok /* GDI+ has an Ok of its own */, path::{Path, PathBuf}, ptr::{null, null_mut}, time::SystemTime};
use windows_sys::{Win32::Graphics::{Gdi::HDC, GdiPlus::*}, core::GUID};

/// The side of the kept picture: enough for every place it is shown in, at any scale.
const SIDE: i32 = 256;
const PNG: GUID = GUID { data1: 0x557C_F406, data2: 0x1A04, data3: 0x11D3, data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E] };
const ORIENTATION: u32 = 0x0112;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").filter(|a| !a.is_empty()).map(|a| PathBuf::from(a).join(r"MoonShell\avatar.png"))
}

/// Whether the user chose a picture here.
pub fn own() -> bool {
    file().is_some_and(|f| f.is_file())
}

/// Back to the Windows account's picture.
pub fn clear() -> std::io::Result<()> {
    file().map_or(Ok(()), std::fs::remove_file)
}

/// Keeps the middle square of the picture `src`, small, so that the original may be moved or deleted. false = not a picture.
pub fn choose(src: &Path) -> bool {
    let Some(dst) = file() else { return false };
    if dst.parent().is_none_or(|d| std::fs::create_dir_all(d).is_err()) { return false; }
    let tmp = dst.with_extension("new.png");
    let ok = unsafe { shrink(src, &tmp) } && std::fs::rename(&tmp, &dst).is_ok();
    if !ok { let _ = std::fs::remove_file(&tmp); }
    ok
}

unsafe fn shrink(src: &Path, dst: &Path) -> bool {
    const ARGB32: i32 = 0x0026_200A;
    unsafe {
        let mut img: *mut GpImage = null_mut();
        if GdipLoadImageFromFile(wide(&src.to_string_lossy()).as_ptr(), &mut img) != 0 || img.is_null() { return false; }
        upright(img);
        let (mut w, mut h) = (0, 0);
        GdipGetImageWidth(img, &mut w);
        GdipGetImageHeight(img, &mut h);
        let (x, y, side) = middle(w as i32, h as i32);
        let (mut small, mut g) = (null_mut(), null_mut());
        let ok = side > 0
            && GdipCreateBitmapFromScan0(SIDE, SIDE, 0, ARGB32, null(), &mut small) == 0
            && GdipGetImageGraphicsContext(small as _, &mut g) == 0
            && GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic) == 0
            && GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality) == 0
            && GdipDrawImageRectRectI(g, img, 0, 0, SIDE, SIDE, x, y, side, side, UnitPixel, null(), 0, null_mut()) == 0
            && GdipSaveImageToFile(small as _, wide(&dst.to_string_lossy()).as_ptr(), &PNG, null()) == 0;
        if !g.is_null() { GdipDeleteGraphics(g); }
        if !small.is_null() { GdipDisposeImage(small as _); }
        GdipDisposeImage(img);
        ok
    }
}

/// The largest square in the middle: (x, y, side).
fn middle(w: i32, h: i32) -> (i32, i32, i32) {
    let side = w.min(h);
    ((w - side) / 2, (h - side) / 2, side)
}

/// How to turn a photo by its EXIF orientation.
fn turn(orientation: u16) -> RotateFlipType {
    match orientation {
        2 => RotateNoneFlipX,
        3 => Rotate180FlipNone,
        4 => Rotate180FlipX,
        5 => Rotate90FlipX,
        6 => Rotate90FlipNone,
        7 => Rotate270FlipX,
        8 => Rotate270FlipNone,
        _ => RotateNoneFlipNone,
    }
}

/// A phone saves photos as the sensor saw them and notes how it was held.
unsafe fn upright(img: *mut GpImage) {
    unsafe {
        let mut size = 0;
        if GdipGetPropertyItemSize(img, ORIENTATION, &mut size) != 0 || size < size_of::<PropertyItem>() as u32 { return; }
        let mut buf = vec![0u64; size.div_ceil(8) as usize];
        let item = buf.as_mut_ptr().cast::<PropertyItem>();
        if GdipGetPropertyItem(img, ORIENTATION, size, item) == 0 && (*item).length >= 2 && !(*item).value.is_null() {
            GdipImageRotateFlip(img, turn((*item).value.cast::<u16>().read_unaligned()));
        }
    }
}

/// Windows keeps the sizes it made of an account's picture under HKLM\...\AccountPicture\Users\<SID>.
fn account() -> Option<PathBuf> {
    let key = format!(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{}", sid()?);
    ["Image96", "Image192", "Image64", "Image48"].iter().find_map(|size| crate::reg::get_text(&key, size).map(PathBuf::from).filter(|p| p.is_file()))
}

fn sid() -> Option<String> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree},
        Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut tok = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 { return None; }
        let (mut buf, mut need, mut sid) = ([0u64; 64], 0, null_mut());
        let ok = GetTokenInformation(tok, TokenUser, buf.as_mut_ptr() as _, size_of_val(&buf) as u32, &mut need) != 0
            && ConvertSidToStringSidW((*(buf.as_ptr() as *const TOKEN_USER)).User.Sid, &mut sid) != 0;
        CloseHandle(tok);
        if !ok { return None; }
        let len = (0..).take_while(|&i| *sid.add(i) != 0).count();
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(sid, len));
        LocalFree(sid as _);
        Some(text)
    }
}

/// The loaded picture, null without one; looked up again when the chosen file changes.
unsafe fn picture() -> *mut GpImage {
    type Stamp = Option<SystemTime>;
    thread_local! { static LOADED: Cell<Option<(Stamp, isize)>> = const { Cell::new(None) }; }
    let chosen = file();
    let stamp = chosen.as_ref().and_then(|f| std::fs::metadata(f).ok()?.modified().ok());
    if let Some((was, img)) = LOADED.get() {
        if was == stamp { return img as _; }
        if img != 0 { unsafe { GdipDisposeImage(img as _) }; }
    }
    let mut img: *mut GpImage = null_mut();
    if let Some(path) = chosen.filter(|_| stamp.is_some()).or_else(account) {
        // from a copy in memory: GDI+ keeps a file open for as long as its picture lives, and nobody could replace it then
        let (mut on_disk, mut copy) = (null_mut(), null_mut());
        unsafe {
            if GdipLoadImageFromFile(wide(&path.to_string_lossy()).as_ptr(), &mut on_disk) == 0 {
                let (mut w, mut h) = (0, 0);
                GdipGetImageWidth(on_disk, &mut w);
                GdipGetImageHeight(on_disk, &mut h);
                const ARGB32: i32 = 0x0026_200A;
                let mut g = null_mut();
                if GdipCreateBitmapFromScan0(w as i32, h as i32, 0, ARGB32, null(), &mut copy) == 0 && GdipGetImageGraphicsContext(copy as _, &mut g) == 0 {
                    GdipDrawImageRectI(g, on_disk, 0, 0, w as i32, h as i32);
                    GdipDeleteGraphics(g);
                    img = copy as _;
                }
                GdipDisposeImage(on_disk);
            }
        }
    }
    LOADED.set(Some((stamp, img as isize)));
    img
}

/// Draws the picture as a disc `s` px across at (x, y). false = there is none, and nothing is drawn.
/// # Safety
/// `g` must be a valid GDI+ graphics.
pub unsafe fn draw_on(g: *mut GpGraphics, x: f32, y: f32, s: f32) -> bool {
    unsafe {
        let img = picture();
        if img.is_null() || g.is_null() { return false; }
        let (mut iw, mut ih) = (0u32, 0u32);
        GdipGetImageWidth(img, &mut iw);
        GdipGetImageHeight(img, &mut ih);
        let mut brush: *mut GpTexture = null_mut();
        if iw == 0 || ih == 0 || GdipCreateTexture(img, WrapModeClamp, &mut brush) != 0 || brush.is_null() { return false; }
        // the picture fills the disc: scaled by its shorter side and centred, then moved to where the disc is
        let k = s / iw.min(ih) as f32;
        GdipScaleTextureTransform(brush, k, k, MatrixOrderAppend);
        GdipTranslateTextureTransform(brush, x - (iw as f32 * k - s) / 2.0, y - (ih as f32 * k - s) / 2.0, MatrixOrderAppend);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
        GdipFillEllipse(g, brush as *mut GpBrush, x, y, s, s);
        GdipDeleteBrush(brush as *mut GpBrush);
        true
    }
}

/// `draw_on` for a device context.
/// # Safety
/// `dc` must be a valid device context.
pub unsafe fn draw(dc: HDC, x: f32, y: f32, s: f32) -> bool {
    unsafe {
        let mut g = null_mut();
        if GdipCreateFromHDC(dc, &mut g) != 0 { return false; }
        let ok = draw_on(g, x, y, s);
        GdipDeleteGraphics(g);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_square_is_kept() {
        assert_eq!(middle(400, 300), (50, 0, 300));
        assert_eq!(middle(300, 500), (0, 100, 300));
    }

    #[test]
    fn a_photo_held_sideways_is_turned() {
        assert_eq!((turn(1), turn(6), turn(8), turn(99)), (RotateNoneFlipNone, Rotate90FlipNone, Rotate270FlipNone, RotateNoneFlipNone));
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        assert!(!unsafe { shrink(Path::new(r"C:\no such picture.png"), &std::env::temp_dir().join("moonshell-no-avatar.png")) });
    }
}
