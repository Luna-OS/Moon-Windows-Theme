//! Shared with the built-in bar settings. Keep the existing DWORDs and defaults.
use super::sections::sw;
use crate::*;
use winrust_common::reg;

const KEY: &str = r"HKCU\Software\MoonShell\Enhancements";
const SWITCHES: [(&str, bool); 2] = [
    ("BlockF1", false),
    ("DragPreviews", false),
];

pub(crate) fn title() -> &'static str {
    t!("Модификации", "Enhancements", es: "Mejoras", ar: "التحسينات", zh: "增强功能", tw: "增強功能", fr: "Améliorations", de: "Erweiterungen", tr: "İyileştirmeler", pl: "Ulepszenia")
}

fn save(key: &str, value: u32) {
    if !reg::set_dword(KEY, key, value) {
        let msg = t!("Не удалось сохранить параметр", "Could not save setting", es: "No se pudo guardar el ajuste", ar: "تعذّر حفظ الإعداد", zh: "无法保存设置", tw: "無法儲存設定", fr: "Impossible d’enregistrer le réglage", de: "Einstellung konnte nicht gespeichert werden", tr: "Ayar kaydedilemedi", pl: "Nie udało się zapisać ustawienia");
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(msg).as_ptr(), wide(title()).as_ptr(), MB_ICONERROR); }
    }
}

pub(super) fn flag(id: u8) -> Option<bool> {
    let &(key, default) = SWITCHES.get(id.checked_sub(70)? as usize)?;
    Some(reg::get_dword(KEY, key).map_or(default, |v| v != 0))
}

pub(super) fn toggle(id: u8) {
    if let Some(on) = flag(id) { save(SWITCHES[(id - 70) as usize].0, u32::from(!on)); }
}

pub(super) fn reset() -> bool {
    let mut ok = true;
    for (key, _) in SWITCHES { ok &= reg::delete_value(KEY, key); }
    ok
}

pub(crate) fn rows() -> Vec<Row> {
    vec![
        Row::Header(t!("Клавиатура и окна", "Keyboard and windows", es: "Teclado y ventanas", ar: "لوحة المفاتيح والنوافذ", zh: "键盘与窗口", tw: "鍵盤與視窗", fr: "Clavier et fenêtres", de: "Tastatur und Fenster", tr: "Klavye ve pencereler", pl: "Klawiatura i okna").into()),
        sw::<70>(t!("Блокировать одиночную F1", "Block F1 pressed alone", es: "Bloquear F1 pulsada sola", ar: "حظر الضغط على F1 وحده", zh: "屏蔽单独按下的 F1", tw: "封鎖單獨按下的 F1", fr: "Bloquer F1 seule", de: "F1 allein blockieren", tr: "Tek başına F1'i engelle", pl: "Blokuj samo naciśnięcie F1")),
        sw::<71>(t!("Перетаскивать миниатюры окон в группе", "Drag to reorder window previews", es: "Arrastrar para reordenar las vistas previas de ventanas", ar: "اسحب لإعادة ترتيب معاينات النوافذ", zh: "拖动以重新排列窗口预览", tw: "拖曳以重新排列視窗預覽", fr: "Réorganiser les aperçus de fenêtres en les faisant glisser", de: "Fenstervorschauen durch Ziehen anordnen", tr: "Pencere önizlemelerini sürükleyerek sırala", pl: "Zmieniaj kolejność podglądów okien przeciąganiem")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_covers_each_setting_once() {
        let ids: Vec<u8> = rows().into_iter().filter_map(|row| match row {
            Row::Switch(_, _, Op::BarFlag(id)) => Some(id),
            Row::Header(_) => None,
            _ => panic!("unexpected row"),
        }).collect();
        assert_eq!(ids, [70, 71]);
        assert_eq!(SWITCHES.len(), ids.len());
    }
}
