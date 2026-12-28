<p align="center"><img src="docs/moon-shell.png" alt="Moon Shell" width="96"></p>
<h1 align="center">Moon Shell</h1>
<p align="center"><b>Dein Windows unterm Mond.</b><br>Taskleiste, Startmenü, Suche, Task-Manager und Einstellungen neu in Rust: nachtblau, lila, klein und schnell.</p>

Moon Shell ersetzt Teile der Windows-Oberfläche durch eigene kleine Programme. Es baut auf [WinRust](https://github.com/HuhDept/WinRust) auf und bringt den Moon-Look mit: Sternenhimmel hinter Leiste und Menüs, Mondsichel als Startknopf, eigene Symbole. Ordner öffnen sich in [Moon Explorer](https://github.com/Luna-OS/Moon-Explorer).

> [!WARNING]
> Moon Shell greift tief ein: Es kann die Windows-Taskleiste ausblenden und die Windows-Suche abschalten. Die `.exe` ist nicht signiert, SmartScreen warnt deshalb. Probier es zuerst auf einem Zweitgerät oder in einer VM.

## Installieren

1. **Altes Moon-Theme entfernen** (nur wenn du es benutzt): `Moon-Theme-Remover.exe` von der [Release-Seite](https://github.com/Luna-OS/Moon-Windows-Theme/releases/latest) starten. Es stellt Hintergrund, Farben, Sounds und Symbole wieder her, leert die Moon-Styles in Windhawk und schaltet diese Mods aus. Windhawk selbst bleibt installiert.
2. `MoonShell.exe` von derselben Seite als Administrator starten.
3. Das Fenster ist ein kleiner Desktop, jedes Fenster darauf ist ein Teil. Anklicken, was du haben willst, dann **Installieren**.

Zuerst nur ansehen: **15 Minuten ohne Installation testen** startet Leiste und Startmenü auf Zeit. Danach ist alles wie vorher.

WinRust und Moon Shell benutzen dieselben Ordner und Tastenkürzel. Ist WinRust installiert, muss es vorher weg; der Installer sagt es dir.

## Was dabei ist

| Teil | Was es macht |
| --- | --- |
| **Moon Look** | Moon-Hintergrund, Dunkelmodus, lila Akzent, Ordnersymbole und Sounds für Windows selbst |
| **Taskleiste** | Durchsichtige Leiste, jede App auf ihrer Glas-Kachel, Mondsichel als Start, eigenes Startmenü, Schnelleinstellungen |
| **Moon Snap** | Fenster nach oben ziehen und eine Anordnung wählen. Mit gehaltener Umschalttaste ordnen sich die anderen Fenster gleich mit an. Ersetzt die Snap-Leiste von Windows |
| **Moon Explorer** | Der Dateimanager. Fehlt er, lädt der Installer ihn von GitHub |
| **Moon Snip** | Screenshots und Aufnahmen mit Win+Umschalt+S und Druck. Fehlt es, lädt der Installer es von GitHub |
| **Lu Wallpaper** | Live-Hintergründe: Videos, GIFs, Webseiten, Shader. Fehlt es, lädt der Installer es von GitHub |
| **Suche** | Dateisuche über alle NTFS-Laufwerke mit Alt+Leertaste |
| **Task-Manager**, **Einstellungen**, **Tastenkürzel** | Eigene Programme statt der von Windows |
| **Fotoanzeige**, **Datenträgeranalyse**, **Notepad, Rechner & Co.** | Kleine Werkzeuge |

Über das Zahnrad an der Leiste kannst du Stil, Farben, Position und Größe ändern. Die Stile von WinRust sind alle noch da, Standard ist **Moon**.

### Ordner und Moon Explorer

Alles, was einen Ordner öffnet, landet in [Moon Explorer](https://github.com/Luna-OS/Moon-Explorer), auch Win+E, „Dieser PC“ und der Papierkorb. Wählst du in Moon Shell eine Datei aus, geht ebenfalls das Fenster von Moon Explorer auf. Fehlt er, übernimmt der Windows-Explorer.

### Profilbild

In den Moon-Einstellungen unten links auf den Kreis neben deinem Namen klicken und ein Bild wählen. Es erscheint dort und im Startmenü.

## Entfernen

`MoonShell.exe` starten und **MoonShell entfernen** wählen, oder über Einstellungen → Apps. Alle Werte werden vor der Änderung gesichert und kommen zurück. Die einzige Ausnahme ist „Apps entfernen“ (`purge`): Gelöschte Windows-Apps kommen nicht wieder.

Falls einmal keine Leiste da ist: Strg+Alt+Entf → Task-Manager → Neuen Task ausführen → `explorer.exe`, dann den Installer starten und Moon Shell entfernen.

## Updates

Moon Shell sieht jede Stunde nach, ob es eine neue Version gibt, und meldet sich dann mit einem Hinweis. Installiert wird erst, wenn du zustimmst; die Datei kommt aus den Releases dieses Projekts und wird mit ihrer Prüfsumme verglichen. Von Hand geht es in den Moon-Einstellungen unter **Updates** oder unten im Installer-Fenster. Ganz ohne Nachfrage aktualisiert der Updater erst, wenn die Versionen signiert sind (`moonshell-sign keygen`, der öffentliche Teil kommt in `update-key.pub`).

## Farben

| Name | Farbe |
| --- | --- |
| Night | `#130F28` |
| Night Light | `#1A1535` |
| Moon Lila | `#8E7CFF` |
| Lila hell | `#B8ABFF` |
| Moonlight | `#EEEAFF` |
| Mondstaub | `#ABA3D6` |

## Bauen

Windows x64, Rust stable mit MSVC:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # Ergebnis: target\release\plugin-launcher.exe
powershell -ExecutionPolicy Bypass -File scripts\check.ps1       # Clippy und Tests
```

Unter Linux lässt sich der Code mit `cargo xwin check --target x86_64-pc-windows-msvc` prüfen. Neue Version veröffentlichen: `version` in `Cargo.toml` erhöhen, dann Actions → release → Run workflow.

| Ordner | Inhalt |
| --- | --- |
| `src/` | der Installer; `install/moon.rs` und `install/look.rs` sind die Moon-Teile |
| `common/` | Gemeinsames, darunter der Stil (`style/`) |
| `plugins/`, `ReShell/` | die Programme |
| `theme/` | Hintergründe, Symbole und Sounds |
| `tools/moon-theme-remover` | entfernt das frühere Theme |
| `tools/upstream_sync.py` | holt eine neuere WinRust-Version herein |
| `legacy/` | das frühere Windhawk-Theme |

## Auf Basis von WinRust

Leiste, Suche, Task-Manager, Einstellungen, Installer und die Technik darunter sind die Arbeit von [HuhDept und den Mitwirkenden von WinRust](https://github.com/HuhDept/WinRust) ([CONTRIBUTORS.md](CONTRIBUTORS.md)), lizenziert unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE). Moon Shell ist ein unabhängiger Fork und kein offizielles WinRust. Von Moon kommen Name, Stil, Symbole, Moon Look, die Anbindung an Moon Explorer und das Entfern-Programm. Das Screenshot-Werkzeug und der Mod-Store von WinRust sind abgeschaltet. Der Text `Screenshots` bzw. `ModStore` = `builtin` unter `HKCU\Software\MoonShell` holt sie zurück.

WinRust hat eine [Erklärung gegen KI-Training durch Anthropic](https://github.com/HuhDept/WinRust/blob/main/ANTHROPIC-AI-TRAINING-REFUSAL.md) veröffentlicht. Sie gilt für den übernommenen Code auch hier weiter.

## Lizenz

Moon-eigene Teile: [MIT](LICENSE). WinRust-Code: MIT oder Apache-2.0 nach Wahl.
