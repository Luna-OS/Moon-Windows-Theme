pub(crate) fn launcher_title() -> &'static str {
    winrust_common::t!("Поиск MoonShell", "MoonShell Search", ar: "بحث MoonShell", zh: "MoonShell 搜索", tw: "MoonShell 搜尋", ja: "MoonShell 検索", pt: "Pesquisa MoonShell", cs: "Vyhledávání MoonShell", es: "Búsqueda de MoonShell", de: "MoonShell-Suche", fr: "Recherche MoonShell", tr: "MoonShell Arama", ko: "MoonShell 검색", uk: "Пошук MoonShell", pl: "Wyszukiwanie MoonShell")
}

pub(crate) fn size_text(b: u64) -> String {
    #[allow(clippy::match_overlapping_arm)] // first match wins
    let (v, u) = match b {
        0..1024 => return format!("{b} B"),
        ..1_048_576 => (b as f64 / 1024.0, "KB"),
        ..1_073_741_824 => (b as f64 / 1_048_576.0, "MB"),
        _ => (b as f64 / 1_073_741_824.0, "GB"),
    };
    format!("{v:.1} {u}")
}

/// "3 файла", "3 files", "3 ファイル", "3 arquivos", "3 个文件": Russian needs three forms, the others one.
pub(crate) fn count_text(n: usize, ru: (&str, &str, &str), en: &str, ja: &str, pt: &str, zh: &str) -> String {
    match winrust_common::lang!() {
        winrust_common::Lang::Ru => format!("{n} {}", match (n % 10, n % 100) {
            (1, x) if x != 11 => ru.0,
            (2..=4, x) if !(12..=14).contains(&x) => ru.1,
            _ => ru.2,
        }),
        winrust_common::Lang::Uk => {
            let forms = match en {
                "file" => ("файл", "файли", "файлів"),
                "item" => ("елемент", "елементи", "елементів"),
                "registry entry" => ("запис", "записи", "записів"),
                _ => ("результат", "результати", "результатів"),
            };
            format!("{n} {}", match (n % 10, n % 100) {
                (1, x) if x != 11 => forms.0,
                (2..=4, x) if !(12..=14).contains(&x) => forms.1,
                _ => forms.2,
            })
        }
        winrust_common::Lang::Pl => {
            let forms = match en {
                "file" => ("plik", "pliki", "plików"),
                "item" => ("element", "elementy", "elementów"),
                "registry entry" => ("wpis rejestru", "wpisy rejestru", "wpisów rejestru"),
                _ => ("wynik", "wyniki", "wyników"),
            };
            format!("{n} {}", match (n, n % 10, n % 100) {
                (1, _, _) => forms.0,
                (_, 2..=4, x) if !(12..=14).contains(&x) => forms.1,
                _ => forms.2,
            })
        }
        winrust_common::Lang::Es => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "archivo",
            ("file", false) => "archivos",
            ("item", true) => "elemento",
            ("item", false) => "elementos",
            ("registry entry", true) => "entrada del registro",
            ("registry entry", false) => "entradas del registro",
            (_, true) => "resultado",
            _ => "resultados",
        }),
        winrust_common::Lang::De => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "Datei",
            ("file", false) => "Dateien",
            ("item", true) => "Element",
            ("item", false) => "Elemente",
            ("registry entry", true) => "Registrierungseintrag",
            ("registry entry", false) => "Registrierungseinträge",
            (_, true) => "Ergebnis",
            _ => "Ergebnisse",
        }),
        winrust_common::Lang::Fr => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "fichier",
            ("file", false) => "fichiers",
            ("item", true) => "élément",
            ("item", false) => "éléments",
            ("registry entry", true) => "entrée du registre",
            ("registry entry", false) => "entrées du registre",
            (_, true) => "résultat",
            _ => "résultats",
        }),
        winrust_common::Lang::Tr => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "dosya",
            ("file", false) => "dosya",
            ("item", true) => "öğe",
            ("item", false) => "öğe",
            ("registry entry", true) => "kayıt defteri girdisi",
            ("registry entry", false) => "kayıt defteri girdisi",
            (_, true) => "sonuç",
            _ => "sonuç",
        }),
        winrust_common::Lang::ZhTw => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "個檔案",
            ("file", false) => "個檔案",
            ("item", true) => "個項目",
            ("item", false) => "個項目",
            ("registry entry", true) => "個登錄檔項目",
            ("registry entry", false) => "個登錄檔項目",
            (_, true) => "筆結果",
            _ => "筆結果",
        }),
        winrust_common::Lang::Ko => format!("{n}{}", match en {
            "file" => "개 파일",
            "item" => "개 항목",
            "registry entry" => "개 레지스트리 항목",
            _ => "개 결과",
        }),
        winrust_common::Lang::Ja => format!("{n} {ja}"),
        winrust_common::Lang::Pt => format!("{n} {pt}"),
        winrust_common::Lang::Zh => format!("{n} {zh}"),
        winrust_common::Lang::Ar => {
            let forms = match en {
                "file" => ("ملف", "ملفان", "ملفات", "ملفًا"),
                "item" => ("عنصر", "عنصران", "عناصر", "عنصرًا"),
                "registry entry" => ("إدخال في السجل", "إدخالان في السجل", "إدخالات في السجل", "إدخالًا في السجل"),
                _ => ("نتيجة", "نتيجتان", "نتائج", "نتيجةً"),
            };
            format!("{n} {}", match (n, n % 100) { (1, _) => forms.0, (2, _) => forms.1, (_, 3..=10) => forms.2, (_, 11..=99) => forms.3, _ => forms.0 })
        }
        winrust_common::Lang::En | winrust_common::Lang::Cs => format!("{n} {en}{}", if n == 1 { "" } else { "s" }),
    }
}

pub(crate) fn files_text(n: usize) -> String {
    count_text(n, ("файл", "файла", "файлов"), "file", "ファイル", "arquivo", "个文件")
}

pub(crate) fn items_text(n: usize) -> String {
    count_text(n, ("элемент", "элемента", "элементов"), "item", "項目", "item", "个项目")
}

pub(crate) fn entries_text(n: usize) -> String {
    count_text(n, ("запись", "записи", "записей"), "registry entry", "エントリ", "entrada", "个注册表项")
}

pub(crate) fn results_text(n: usize) -> String {
    count_text(n, ("результат", "результата", "результатов"), "result", "件", "resultado", "个结果")
}


pub(crate) fn purge_working_hint() -> &'static str {
    winrust_common::t!("Окно можно свернуть: удаление продолжится, а результат останется здесь.", "You can minimize this window: the work goes on and the result stays here.", ar: "يمكنك تصغير هذه النافذة: يستمر العمل وتبقى النتيجة هنا.", ja: "このウィンドウは最小化できます。処理は続き、結果はここに残ります。", pt: "Você pode minimizar esta janela: o trabalho continua e o resultado fica aqui.", zh: "可以最小化此窗口：操作会继续，结果会保留在这里。", es: "Puedes minimizar esta ventana: el trabajo sigue y el resultado se queda aquí.", de: "Sie können dieses Fenster minimieren: Es läuft weiter, und das Ergebnis bleibt hier stehen.", fr: "Vous pouvez réduire cette fenêtre\u{00A0}: le travail continue et le résultat reste ici.", tr: "Bu pencereyi simge durumuna küçültebilirsin: işlem sürer, sonuç burada kalır.", tw: "可以將此視窗最小化：作業會繼續，結果會保留在這裡。", ko: "이 창은 최소화해도 됩니다. 작업은 계속되고 결과는 여기에 남습니다.", uk: "Це вікно можна згорнути: видалення триватиме, а результат залишиться тут.", pl: "Możesz zminimalizować to okno: praca trwa dalej, a wynik zostanie tutaj.")
}

