//! rexinator: read a Tmuxinator-style YAML file and rebuild its layout in Rex.
//!
//! Usage: rexinator examples/three.yml
//!
//! Each window becomes a new Rex window, its panes arranged by tmux's preset
//! layouts: even-horizontal (default), even-vertical, main-vertical,
//! main-horizontal or tiled. `pre_window` and then each pane's commands are
//! typed into its shell. `startup_window` (name or 0-based index) and
//! `startup_pane` (0-based index) pick what is focused at the end.

use serde_yaml::Value;
use std::process::Command;

struct Pane {
    label: Option<String>,
    commands: Vec<String>,
}

fn main() {
    let usage = "usage: rexinator FILE.yml\n\nRebuild a tmuxinator-style layout in Rex.";
    let path = match std::env::args().nth(1).as_deref() {
        Some("-h" | "--help") => {
            println!("{usage}");
            return;
        }
        Some("-V" | "--version" | "version") => {
            println!("rexinator {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some(p) => p.to_string(),
        None => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
    };
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    let config: Value = serde_yaml::from_str(&text).unwrap_or_else(|e| die(&format!("{path}: {e}")));

    let root = config["root"].as_str().map(expand_home);
    let pre_window = commands(&config["pre_window"]);
    let windows = config["windows"].as_sequence().unwrap_or_else(|| die("no `windows` list"));

    let mut built: Vec<(String, Vec<String>)> = Vec::new();
    for window in windows {
        // Each window is a one-entry map: `- name: ...`
        let Some((name, body)) = window.as_mapping().and_then(|m| m.iter().next()) else {
            die("each window must look like `- name: ...`");
        };
        let name = scalar(name);
        let (layout, panes, win_root) = match body {
            // `- logs: tail -f log` is a window with one pane.
            Value::Mapping(_) => (
                body["layout"].as_str().unwrap_or("even-horizontal").to_string(),
                body["panes"].as_sequence().map(|p| p.iter().map(parse_pane).collect()).unwrap_or_default(),
                body["root"].as_str().map(expand_home),
            ),
            other => ("even-horizontal".to_string(), vec![parse_pane(other)], None),
        };
        let panes: Vec<Pane> = if panes.is_empty() { vec![Pane { label: None, commands: vec![] }] } else { panes };
        let cwd = win_root.or_else(|| root.clone());
        let blocks = build_window(&name, &layout, &panes, cwd.as_deref(), &pre_window);
        built.push((name, blocks));
    }

    // Focus the startup window (default: the first) and pane within it.
    let window = match &config["startup_window"] {
        Value::Null => Some(0),
        Value::Number(n) => n.as_u64().map(|i| i as usize).filter(|&i| i < built.len()),
        other => {
            let want = scalar(other);
            built.iter().position(|(name, _)| *name == want)
        }
    }
    .unwrap_or_else(|| die("startup_window: no such window"));
    let blocks = &built[window].1;
    let pane = match &config["startup_pane"] {
        Value::Null => 0,
        v => v.as_u64().map(|i| i as usize).filter(|&i| i < blocks.len()).unwrap_or_else(|| die("startup_pane: no such pane")),
    };
    rex(&["focus".into(), blocks[pane].clone()]);
}

/// A pane is a command, a list of commands, or `name: command(s)`.
fn parse_pane(v: &Value) -> Pane {
    match v {
        Value::Mapping(m) => {
            let (k, cmds) = m.iter().next().unwrap_or_else(|| die("empty pane"));
            Pane { label: Some(scalar(k)), commands: commands(cmds) }
        }
        other => Pane { label: None, commands: commands(other) },
    }
}

fn commands(v: &Value) -> Vec<String> {
    match v {
        Value::Null => vec![],
        Value::Sequence(s) => s.iter().map(scalar).collect(),
        other => vec![scalar(other)],
    }
}

/// One split: create pane `pane` by splitting pane `anchor` in `dir`, giving
/// the new block `ratio` percent of the anchor's space.
struct Step {
    pane: usize,
    anchor: usize,
    dir: &'static str,
    ratio: usize,
}

/// Ratio for the `j`th new pane (1-based) in a line of `m` panes built by
/// repeatedly splitting the last one, so every pane in the line is equal.
fn even(m: usize, j: usize) -> usize {
    100 * (m - j) / (m - j + 1)
}

/// A line of panes `first..first+m`, each splitting the previous one.
fn line(first: usize, m: usize, dir: &'static str) -> Vec<Step> {
    (1..m).map(|j| Step { pane: first + j, anchor: first + j - 1, dir, ratio: even(m, j) }).collect()
}

/// The splits that turn pane 0 into a window of `n` panes in tmux `layout`.
fn plan(layout: &str, n: usize) -> Vec<Step> {
    match layout {
        "even-horizontal" => line(0, n, "right"),
        "even-vertical" => line(0, n, "below"),
        // Pane 0 is the main pane; the rest share the other half.
        "main-vertical" | "main-horizontal" if n > 1 => {
            let (main_dir, rest_dir) = if layout == "main-vertical" { ("right", "below") } else { ("below", "right") };
            let mut steps = vec![Step { pane: 1, anchor: 0, dir: main_dir, ratio: 50 }];
            steps.extend(line(1, n - 1, rest_dir));
            steps
        }
        "main-vertical" | "main-horizontal" => vec![],
        // tmux's grid: grow rows, then columns, until everything fits.
        // Panes fill row by row; a short last row stretches across.
        "tiled" => {
            let (mut rows, mut cols) = (1, 1);
            while rows * cols < n {
                rows += 1;
                if rows * cols < n {
                    cols += 1;
                }
            }
            let rows = n.div_ceil(cols);
            // First the left pane of each row, stacked; then each row's columns.
            let mut steps: Vec<Step> = (1..rows)
                .map(|r| Step { pane: r * cols, anchor: (r - 1) * cols, dir: "below", ratio: even(rows, r) })
                .collect();
            for r in 0..rows {
                steps.extend(line(r * cols, cols.min(n - r * cols), "right"));
            }
            steps
        }
        other => {
            eprintln!("rexinator: layout `{other}` not supported, using even-horizontal");
            line(0, n, "right")
        }
    }
}

/// Build one window and return its block IDs in pane order.
fn build_window(name: &str, layout: &str, panes: &[Pane], cwd: Option<&str>, pre_window: &[String]) -> Vec<String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "zsh".into());
    let label = |i: usize| panes[i].label.clone().unwrap_or_else(|| format!("{name}.{i}"));
    let tail = |i: usize| {
        let mut args = vec!["--label".to_string(), label(i)];
        if let Some(dir) = cwd {
            args.extend(["--cwd".into(), dir.into()]);
        }
        args.extend(["--".into(), shell.clone(), "-l".into()]);
        args
    };

    // Pane 0: `rex run` opens a new window. The rest split existing panes.
    let mut blocks: Vec<Option<String>> = vec![None; panes.len()];
    let mut args = vec!["run".to_string()];
    args.extend(tail(0));
    blocks[0] = Some(rex(&args));
    for step in plan(layout, panes.len()) {
        let anchor = blocks[step.anchor].clone().expect("anchor pane is built first");
        let mut args: Vec<String> =
            vec!["split".into(), "-b".into(), anchor, "--split".into(), step.dir.into(), "--ratio".into(), step.ratio.to_string()];
        args.extend(tail(step.pane));
        blocks[step.pane] = Some(rex(&args));
    }
    let blocks: Vec<String> = blocks.into_iter().map(|b| b.expect("every pane is built")).collect();

    // Type commands once the layout is final, so they see their real size.
    for (block, pane) in blocks.iter().zip(panes) {
        for cmd in pre_window.iter().chain(&pane.commands) {
            rex(&["send".into(), "-b".into(), block.clone(), format!("{cmd}\n")]);
        }
    }
    blocks
}

/// Run `rex ARGS...` and return its trimmed stdout (the new block's ID).
fn rex(args: &[String]) -> String {
    let out = Command::new("rex").args(args).output().unwrap_or_else(|e| die(&format!("running rex: {e}")));
    if !out.status.success() {
        die(&format!("rex {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => die("expected a plain value"),
    }
}

fn expand_home(p: &str) -> String {
    match (p.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

fn die(msg: &str) -> ! {
    eprintln!("rexinator: {msg}");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUTS: [&str; 5] = ["even-horizontal", "even-vertical", "main-vertical", "main-horizontal", "tiled"];

    /// Apply a plan the way `rex split` does and return each pane's
    /// [x, y, w, h] as fractions of the window.
    fn simulate(layout: &str, n: usize) -> Vec<[f64; 4]> {
        let mut rects: Vec<Option<[f64; 4]>> = vec![None; n];
        rects[0] = Some([0.0, 0.0, 1.0, 1.0]);
        for s in plan(layout, n) {
            assert!(rects[s.pane].is_none(), "{layout}/{n}: pane {} built twice", s.pane);
            let [x, y, w, h] = rects[s.anchor].unwrap_or_else(|| panic!("{layout}/{n}: anchor {} not built yet", s.anchor));
            let r = s.ratio as f64 / 100.0;
            let (old, new) = match s.dir {
                "right" => ([x, y, w * (1.0 - r), h], [x + w * (1.0 - r), y, w * r, h]),
                "below" => ([x, y, w, h * (1.0 - r)], [x, y + h * (1.0 - r), w, h * r]),
                d => panic!("unexpected direction {d}"),
            };
            rects[s.anchor] = Some(old);
            rects[s.pane] = Some(new);
        }
        rects.into_iter().enumerate().map(|(i, r)| r.unwrap_or_else(|| panic!("{layout}/{n}: pane {i} never built"))).collect()
    }

    /// Compare to expected rects, allowing for whole-percent ratios.
    fn check(layout: &str, want: &[[f64; 4]]) {
        let got = simulate(layout, want.len());
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!(g.iter().zip(w).all(|(a, b)| (a - b).abs() < 0.01), "{layout} pane {i}: got {g:?}, want {w:?}");
        }
    }

    const T: f64 = 1.0 / 3.0;

    #[test]
    fn even_horizontal() {
        check("even-horizontal", &[[0.0, 0.0, T, 1.0], [T, 0.0, T, 1.0], [2.0 * T, 0.0, T, 1.0]]);
    }

    #[test]
    fn even_vertical() {
        check("even-vertical", &[[0.0, 0.0, 1.0, T], [0.0, T, 1.0, T], [0.0, 2.0 * T, 1.0, T]]);
    }

    #[test]
    fn main_vertical() {
        check("main-vertical", &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]);
        // Extra panes share the right half equally.
        check("main-vertical", &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, T], [0.5, T, 0.5, T], [0.5, 2.0 * T, 0.5, T]]);
    }

    #[test]
    fn main_horizontal() {
        check("main-horizontal", &[[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]);
    }

    #[test]
    fn tiled_square() {
        check("tiled", &[[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.5, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]]);
    }

    #[test]
    fn tiled_short_last_row_stretches() {
        // 3 panes: 2x2 grid, the lone pane in row 2 spans the width.
        check("tiled", &[[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.5, 0.5], [0.0, 0.5, 1.0, 0.5]]);
        // 5 panes: 3 rows of 2 columns, as tmux does it.
        check(
            "tiled",
            &[[0.0, 0.0, 0.5, T], [0.5, 0.0, 0.5, T], [0.0, T, 0.5, T], [0.5, T, 0.5, T], [0.0, 2.0 * T, 1.0, T]],
        );
    }

    #[test]
    fn tiled_grid_shape_matches_tmux() {
        // (panes, rows, cols) from tmux's layout_set_tiled.
        for (n, rows, cols) in [(1, 1, 1), (2, 2, 1), (4, 2, 2), (6, 3, 2), (7, 3, 3), (9, 3, 3), (10, 4, 3)] {
            let rects = simulate("tiled", n);
            let distinct = |f: fn(&[f64; 4]) -> f64| {
                let mut v: Vec<i64> = rects.iter().map(|r| (f(r) * 1000.0).round() as i64).collect();
                v.sort();
                v.dedup();
                v.len()
            };
            assert_eq!(distinct(|r| r[1]), rows, "tiled/{n} rows");
            assert_eq!(distinct(|r| r[0]), cols, "tiled/{n} cols");
        }
    }

    #[test]
    fn single_pane_needs_no_splits() {
        for layout in LAYOUTS {
            assert!(plan(layout, 1).is_empty(), "{layout}");
        }
    }

    #[test]
    fn unknown_layout_falls_back_to_even_horizontal() {
        let a = simulate("bogus", 4);
        let b = simulate("even-horizontal", 4);
        assert_eq!(a, b);
    }

    #[test]
    fn every_layout_fills_the_window_without_overlap() {
        for layout in LAYOUTS {
            for n in 1..=12 {
                let rects = simulate(layout, n);
                let area: f64 = rects.iter().map(|r| r[2] * r[3]).sum();
                assert!((area - 1.0).abs() < 1e-9, "{layout}/{n}: area {area}");
                for (i, a) in rects.iter().enumerate() {
                    assert!(a[2] > 0.0 && a[3] > 0.0, "{layout}/{n}: pane {i} is empty");
                    for b in &rects[i + 1..] {
                        let overlap = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]) > 1e-9
                            && (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]) > 1e-9;
                        assert!(!overlap, "{layout}/{n}: panes overlap: {a:?} {b:?}");
                    }
                }
            }
        }
    }
}
