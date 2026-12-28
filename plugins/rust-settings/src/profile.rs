//! rust-settings: the user's picture, in the sidebar and in the Start menu.
use crate::*;
use winrust_common::avatar;

/// The account's rows on the About page, which the user's pill in the sidebar opens.
pub(crate) fn rows() -> Vec<Row> {
    let mut rows = vec![
        Row::Header(t!("Профиль", "Profile", ar: "الملف الشخصي", ja: "プロフィール", pt: "Perfil", zh: "个人资料", es: "Perfil", de: "Profil", fr: "Profil", tr: "Profil", tw: "個人檔案", ko: "프로필", uk: "Профіль", pl: "Profil").into()),
        Row::Item(t!("Выбрать фото профиля…", "Choose a profile picture…", ar: "اختيار صورة الملف الشخصي…", ja: "プロフィール画像を選ぶ…", pt: "Escolher foto do perfil…", zh: "选择头像…", es: "Elegir foto de perfil…", de: "Profilbild wählen …", fr: "Choisir une photo de profil…", tr: "Profil resmi seç…", tw: "選擇大頭貼…", ko: "프로필 사진 선택…", uk: "Вибрати фото профілю…", pl: "Wybierz zdjęcie profilowe…").into(), String::new(), Cmd::ProfilePicture),
    ];
    if avatar::own() {
        rows.push(Row::Item(t!("Убрать фото профиля", "Remove the profile picture", ar: "إزالة صورة الملف الشخصي", ja: "プロフィール画像を削除", pt: "Remover foto do perfil", zh: "移除头像", es: "Quitar foto de perfil", de: "Profilbild entfernen", fr: "Retirer la photo de profil", tr: "Profil resmini kaldır", tw: "移除大頭貼", ko: "프로필 사진 제거", uk: "Прибрати фото профілю", pl: "Usuń zdjęcie profilowe").into(), String::new(), Cmd::NoProfilePicture));
    }
    rows
}

pub(crate) fn choose(hwnd: HWND) {
    let Some(file) = sys::pick_file(hwnd, &backdrop::image_filter()) else { return };
    if avatar::choose(std::path::Path::new(&file)) {
        again(hwnd);
    } else {
        input::note(t!("Не удалось открыть эту картинку", "This picture could not be opened", ar: "تعذر فتح هذه الصورة", ja: "この画像を開けませんでした", pt: "Não foi possível abrir esta imagem", zh: "无法打开此图片", es: "No se pudo abrir esta imagen", de: "Dieses Bild ließ sich nicht öffnen", fr: "Impossible d’ouvrir cette image", tr: "Bu resim açılamadı", tw: "無法開啟這張圖片", ko: "이 사진을 열 수 없습니다", uk: "Не вдалося відкрити це зображення", pl: "Nie można otworzyć tego obrazu").into());
    }
}

pub(crate) fn clear(hwnd: HWND) {
    if let Err(e) = avatar::clear() { input::note(e.to_string()); }
    again(hwnd);
}

fn again(hwnd: HWND) {
    let p = pages(); // "Remove" comes and goes
    APP.with_borrow_mut(|a| a.pages = p);
    unsafe {
        refresh_page(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}
