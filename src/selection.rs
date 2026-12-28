//! Default component selection for the installer window and `install all`.

/// Resolve explicit names and "all" in installer table order, regardless of the argument order.
pub(crate) fn install_order<'a, I: Iterator<Item = usize>>(
    names: &[&'a str],
    defaults: impl Fn() -> I,
    find: impl Fn(&str) -> Option<usize>,
) -> Result<Vec<usize>, &'a str> {
    let mut indices = Vec::new();
    for &name in names {
        if name == "all" {
            indices.extend(defaults());
        } else {
            indices.push(find(name).ok_or(name)?);
        }
    }
    indices.sort_unstable();
    indices.dedup();
    Ok(indices)
}

/// What the window's button does with the switches: (to remove, to install). A switch says "I want this installed", so
/// only the difference is touched. `rows` is in install order; removal runs backwards.
pub(crate) fn plan(rows: &[usize], installed: impl Fn(usize) -> bool, wanted: impl Fn(usize) -> bool) -> (Vec<usize>, Vec<usize>) {
    let remove = rows.iter().rev().copied().filter(|&i| installed(i) && !wanted(i)).collect();
    let install = rows.iter().copied().filter(|&i| !installed(i) && wanted(i)).collect();
    (remove, install)
}

/// Which installed plugins `update all` refreshes: non-cleanup components only (debloat/purge would re-apply).
pub(crate) fn updatable_all(plugins: impl IntoIterator<Item = (usize, bool, bool, bool)>) -> Vec<usize> {
    plugins.into_iter().filter(|&(_, has_actions, updatable, installed)| has_actions && updatable && installed).map(|(i, ..)| i).collect()
}

/// Whether `update <plugin>` must require `--yes` and print the plugin's warning first.
pub(crate) fn update_needs_yes(updatable: bool) -> bool {
    !updatable
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum UpdateAction { Confirm, RefreshPurge, RefreshDebloat, Install }

pub(crate) fn update_action(name: &str, updatable: bool, yes: bool) -> UpdateAction {
    if update_needs_yes(updatable) && !yes { return UpdateAction::Confirm; }
    // These installers invoke --apply. An update may replace the tool but must not run it.
    match name {
        "purge" => UpdateAction::RefreshPurge,
        "debloat" => UpdateAction::RefreshDebloat,
        _ => UpdateAction::Install,
    }
}

/// The tools that replace nothing in Windows: the window installs them without questions.
pub(crate) fn replaces_nothing(name: &str) -> bool {
    matches!(name, "wiztree" | "photoview" | "rust-settings")
}

/// The parts that make Moon Shell what it is. What they change in Windows comes back on uninstall, and the window asks first.
fn core(name: &str) -> bool {
    matches!(name, "topbar" | "moon-look" | "moon-explorer" | "moon-snip" | "lu-wallpaper" | "rust-search" | "rtaskmgr-win32" | "rust-shortcuts")
}

/// What the window has picked when it opens: what is installed, and on a system without MoonShell its core and the tools that
/// replace nothing.
pub(crate) fn preselected(name: &str, installed: bool, fresh: bool) -> bool {
    installed || (fresh && (core(name) || replaces_nothing(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_order_expands_defaults_and_deduplicates_in_table_order() {
        let plugins = ["rust-search", "topbar", "wiztree", "purge"];
        let defaults = || [0, 1].into_iter();
        let find = |name: &str| plugins.iter().position(|&plugin| plugin == name);
        assert_eq!(install_order(&["wiztree", "all", "topbar"], defaults, find), Ok(vec![0, 1, 2]));
        assert_eq!(install_order(&["purge", "unknown"], defaults, find), Err("unknown"));
    }

    #[test]
    fn plan_touches_only_the_difference() {
        // 0 installed+wanted, 1 installed+unwanted, 2 new+wanted, 3 new+unwanted, 4 installed+unwanted
        let inst = [true, true, false, false, true];
        let want = [true, false, true, false, false];
        let (rm, add) = plan(&[0, 1, 2, 3, 4], |i| inst[i], |i| want[i]);
        assert_eq!(rm, vec![4, 1]); // backwards
        assert_eq!(add, vec![2]);
    }

    #[test]
    fn window_starts_as_the_system_is_and_a_fresh_one_with_the_core() {
        for name in ["wintools", "debloat", "purge", "future-plugin"] {
            assert!(!preselected(name, false, true), "{name}");
            assert!(preselected(name, true, false), "{name}");
        }
        for name in ["wiztree", "photoview", "rust-settings", "topbar", "moon-look", "moon-explorer", "lu-wallpaper", "rust-search", "rtaskmgr-win32"] {
            assert!(preselected(name, false, true), "{name}");
            assert!(!preselected(name, false, false), "{name}"); // removed on purpose earlier: not picked again
        }
    }

    #[test]
    fn explicit_cleanup_updates_never_apply_cleanup() {
        use UpdateAction::*;
        for (name, action) in [("purge", RefreshPurge), ("debloat", RefreshDebloat)] {
            assert_eq!(update_action(name, false, false), Confirm);
            assert_eq!(update_action(name, false, true), action);
        }
        assert_eq!(update_action("topbar", true, false), Install);
        assert_eq!(update_action("extra", false, false), Confirm);
        assert_eq!(update_action("extra", false, true), Install);
    }

    #[test]
    fn update_all_skips_cleanup_extras_and_single_extra_needs_yes() {
        // (index, has_actions, updatable, installed)
        let plugins = [
            (0, true, true, true),    // installed non-cleanup plugin (including wintools / moon-explorer) -> updated
            (1, true, true, false),   // not installed -> skipped
            (2, false, true, true),   // stub -> skipped
            (3, true, false, true),   // cleanup (debloat / purge) installed -> skipped by `update all`
        ];
        assert_eq!(updatable_all(plugins), vec![0]);
        assert!(!update_needs_yes(true));
        assert!(update_needs_yes(false));
    }
}
