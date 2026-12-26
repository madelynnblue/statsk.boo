//! Server-rendered inline SVG charts for the game page.
//!
//! Statsbooks record jams, not wall-clock timestamps, so the x-axis is jam
//! order. Jam numbers restart each period, so labels are period-prefixed and
//! the first period boundary is marked as halftime. The charts are plain SVG
//! strings with CSS classes; `game.html` supplies the colours and sizing.

use crate::models::GameData;
use std::collections::HashMap;
use std::fmt::Write;

const WIDTH: f64 = 800.0;
const MARGIN_LEFT: f64 = 46.0;
const MARGIN_RIGHT: f64 = 14.0;
const PLOT_WIDTH: f64 = WIDTH - MARGIN_LEFT - MARGIN_RIGHT;

// Score progression: cumulative score panel, then a running-differential panel.
const SCORE_TOP: f64 = 24.0;
const SCORE_BOTTOM: f64 = 174.0;
const DIFF_TOP: f64 = 190.0;
const DIFF_BOTTOM: f64 = 244.0;
const SCORE_LABEL_Y: f64 = 262.0;
const SCORE_CHART_HEIGHT: f64 = 272.0;

// Jam by jam: per-jam margin bars, then two lead-strip rows.
const BARS_TOP: f64 = 16.0;
const BARS_BOTTOM: f64 = 126.0;
const LEAD_HOME_TOP: f64 = 142.0;
const LEAD_AWAY_TOP: f64 = 159.0;
const LEAD_ROW_HEIGHT: f64 = 13.0;
const JAM_LABEL_Y: f64 = 190.0;
const JAM_CHART_HEIGHT: f64 = 198.0;

struct JamPoint {
    period: u8,
    number: u16,
    home_points: i16,
    away_points: i16,
    home_lead: bool,
    away_lead: bool,
    /// Display strings for the jammer (and star-pass receiver, when present).
    home_jammer: Option<String>,
    away_jammer: Option<String>,
}

struct Flow {
    jams: Vec<JamPoint>,
    /// Cumulative scores, with the score before jam 1 at index 0.
    home_cum: Vec<i16>,
    away_cum: Vec<i16>,
    /// Number of jams in each non-empty period.
    period_lengths: Vec<usize>,
    /// Jam counts at each period boundary except the final one.
    boundaries: Vec<usize>,
}

/// Flattens the periods into one jam sequence. Returns `None` when the
/// statsbook has no jams to chart.
fn build_flow(game: &GameData) -> Option<Flow> {
    let home_names: HashMap<&str, &str> = game
        .home
        .skaters
        .iter()
        .map(|skater| (skater.number.as_str(), skater.name.as_str()))
        .collect();
    let away_names: HashMap<&str, &str> = game
        .away
        .skaters
        .iter()
        .map(|skater| (skater.number.as_str(), skater.name.as_str()))
        .collect();
    let mut jams = Vec::new();
    let mut period_lengths = Vec::new();
    for period in &game.periods {
        if period.jams.is_empty() {
            continue;
        }
        period_lengths.push(period.jams.len());
        jams.extend(period.jams.iter().map(|jam| JamPoint {
            period: period.number,
            number: jam.number,
            home_points: jam.home.score,
            away_points: jam.away.score,
            home_lead: jam.home.lead,
            away_lead: jam.away.lead,
            home_jammer: jammer_display(
                jam.home.jammer.as_deref(),
                jam.home.star_pass_jammer.as_deref(),
                &home_names,
            ),
            away_jammer: jammer_display(
                jam.away.jammer.as_deref(),
                jam.away.star_pass_jammer.as_deref(),
                &away_names,
            ),
        }));
    }
    if jams.is_empty() {
        return None;
    }

    let mut home_cum = Vec::with_capacity(jams.len() + 1);
    let mut away_cum = Vec::with_capacity(jams.len() + 1);
    home_cum.push(0);
    away_cum.push(0);
    let (mut home, mut away) = (0i16, 0i16);
    for jam in &jams {
        home = home.saturating_add(jam.home_points);
        away = away.saturating_add(jam.away_points);
        home_cum.push(home);
        away_cum.push(away);
    }

    let mut boundaries = Vec::new();
    let mut jam_count = 0;
    for (index, length) in period_lengths.iter().enumerate() {
        jam_count += length;
        if index + 1 < period_lengths.len() {
            boundaries.push(jam_count);
        }
    }

    Some(Flow {
        jams,
        home_cum,
        away_cum,
        period_lengths,
        boundaries,
    })
}

fn jammer_display(
    jammer: Option<&str>,
    star_pass: Option<&str>,
    names: &HashMap<&str, &str>,
) -> Option<String> {
    let label = |number: &str| match names.get(number) {
        Some(name) => format!("{number} {name}"),
        None => number.to_string(),
    };
    match (jammer, star_pass) {
        (Some(jammer), Some(star_pass)) => {
            Some(format!("{} → {}", label(jammer), label(star_pass)))
        }
        (Some(jammer), None) => Some(label(jammer)),
        (None, Some(star_pass)) => Some(label(star_pass)),
        (None, None) => None,
    }
}

fn jam_title(flow: &Flow, index: usize, home_label: &str, away_label: &str) -> String {
    let jam = &flow.jams[index];
    format!(
        "P{} J{} — Total: {} {}–{} {} — Jam: {}–{} — Home jammer: {} — Away jammer: {}",
        jam.period,
        jam.number,
        home_label,
        flow.home_cum[index + 1],
        flow.away_cum[index + 1],
        away_label,
        jam.home_points,
        jam.away_points,
        jam.home_jammer.as_deref().unwrap_or("—"),
        jam.away_jammer.as_deref().unwrap_or("—"),
    )
}

/// Cumulative home and away scores by jam, with the running differential
/// shaded underneath and a halftime marker at the period boundary.
pub fn score_progression_svg(
    game: &GameData,
    home_label: &str,
    away_label: &str,
) -> Option<String> {
    let flow = build_flow(game)?;
    let n = flow.jams.len();
    let title = format!("Score progression: {home_label} vs {away_label}");
    let mut out = svg_opening(SCORE_CHART_HEIGHT, &title);

    let max_score = flow
        .home_cum
        .iter()
        .chain(&flow.away_cum)
        .copied()
        .max()
        .unwrap_or(0)
        .max(1);
    let score_step = nice_step(max_score as f64 / 4.0).max(1.0);
    let score_max = ((max_score as f64 / score_step).ceil() * score_step).max(score_step);
    let score_y =
        |value: i16| SCORE_BOTTOM - (value as f64 / score_max) * (SCORE_BOTTOM - SCORE_TOP);

    let tick_count = (score_max / score_step).round() as i64;
    for tick in 0..=tick_count {
        let value = tick as f64 * score_step;
        let y = SCORE_BOTTOM - (value / score_max) * (SCORE_BOTTOM - SCORE_TOP);
        let class = if tick == 0 { "flow-axis" } else { "flow-grid" };
        write!(
            &mut out,
            r#"<line class="{class}" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"#,
            MARGIN_LEFT,
            y,
            WIDTH - MARGIN_RIGHT,
            y
        )
        .unwrap();
        write!(
            &mut out,
            r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">{}</text>"#,
            MARGIN_LEFT - 6.0,
            y + 3.0,
            value.round() as i64
        )
        .unwrap();
    }

    for (class, values) in [
        ("flow-line-home", &flow.home_cum),
        ("flow-line-away", &flow.away_cum),
    ] {
        let points: Vec<(f64, f64)> = values
            .iter()
            .enumerate()
            .map(|(index, value)| (x_at(index, n), score_y(*value)))
            .collect();
        write!(
            &mut out,
            r#"<polyline class="{class}" points="{}"/>"#,
            polyline(&points)
        )
        .unwrap();
    }

    write_period_boundaries(&mut out, &flow, n, SCORE_TOP, DIFF_BOTTOM, SCORE_TOP - 10.0);

    let diffs: Vec<i16> = flow
        .home_cum
        .iter()
        .zip(&flow.away_cum)
        .map(|(home, away)| home - away)
        .collect();
    let max_abs_diff = diffs.iter().map(|diff| diff.abs()).max().unwrap_or(0);
    let diff_scale = max_abs_diff.max(1) as f64;
    let diff_mid = (DIFF_TOP + DIFF_BOTTOM) / 2.0;
    let diff_half = (DIFF_BOTTOM - DIFF_TOP) / 2.0;
    let diff_y = |value: i16| diff_mid - (value as f64 / diff_scale) * diff_half;

    write!(
        &mut out,
        r#"<line class="flow-zero" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"#,
        MARGIN_LEFT,
        diff_mid,
        WIDTH - MARGIN_RIGHT,
        diff_mid
    )
    .unwrap();

    let mut home_area = String::new();
    let mut away_area = String::new();
    for index in 0..n {
        let x0 = x_at(index, n);
        let x1 = x_at(index + 1, n);
        let d0 = diffs[index];
        let d1 = diffs[index + 1];
        if d0 == 0 && d1 == 0 {
            continue;
        }
        if d0 >= 0 && d1 >= 0 {
            home_area.push_str(&polygon_path(&[
                (x0, diff_y(d0)),
                (x1, diff_y(d1)),
                (x1, diff_mid),
                (x0, diff_mid),
            ]));
        } else if d0 <= 0 && d1 <= 0 {
            away_area.push_str(&polygon_path(&[
                (x0, diff_y(d0)),
                (x1, diff_y(d1)),
                (x1, diff_mid),
                (x0, diff_mid),
            ]));
        } else {
            let xc = x0 + (x1 - x0) * (d0 as f64) / ((d0 - d1) as f64);
            if d0 > 0 {
                home_area.push_str(&polygon_path(&[
                    (x0, diff_y(d0)),
                    (xc, diff_mid),
                    (x0, diff_mid),
                ]));
                away_area.push_str(&polygon_path(&[
                    (xc, diff_mid),
                    (x1, diff_y(d1)),
                    (x1, diff_mid),
                ]));
            } else {
                away_area.push_str(&polygon_path(&[
                    (x0, diff_y(d0)),
                    (xc, diff_mid),
                    (x0, diff_mid),
                ]));
                home_area.push_str(&polygon_path(&[
                    (xc, diff_mid),
                    (x1, diff_y(d1)),
                    (x1, diff_mid),
                ]));
            }
        }
    }
    if !home_area.is_empty() {
        write!(
            &mut out,
            r#"<path class="flow-area-home" d="{home_area}"/>"#
        )
        .unwrap();
    }
    if !away_area.is_empty() {
        write!(
            &mut out,
            r#"<path class="flow-area-away" d="{away_area}"/>"#
        )
        .unwrap();
    }

    let diff_points: Vec<(f64, f64)> = diffs
        .iter()
        .enumerate()
        .map(|(index, diff)| (x_at(index, n), diff_y(*diff)))
        .collect();
    write!(
        &mut out,
        r#"<polyline class="flow-diff-line" points="{}"/>"#,
        polyline(&diff_points)
    )
    .unwrap();

    write!(
        &mut out,
        r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">0</text>"#,
        MARGIN_LEFT - 6.0,
        diff_mid + 3.0
    )
    .unwrap();
    if max_abs_diff > 0 {
        write!(
            &mut out,
            r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">+{}</text>"#,
            MARGIN_LEFT - 6.0,
            DIFF_TOP + 9.0,
            max_abs_diff
        )
        .unwrap();
        write!(
            &mut out,
            r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">-{}</text>"#,
            MARGIN_LEFT - 6.0,
            DIFF_BOTTOM,
            max_abs_diff
        )
        .unwrap();
    }

    write_jam_axis(&mut out, &flow, n, DIFF_BOTTOM, SCORE_LABEL_Y);
    write_jam_hover_targets(
        &mut out,
        &flow,
        n,
        SCORE_TOP,
        DIFF_BOTTOM,
        home_label,
        away_label,
    );
    out.push_str("</svg>");
    Some(out)
}

/// One bar per jam showing the home-minus-away point margin, plus a two-row
/// strip marking which team earned lead in each jam.
pub fn jam_margin_svg(game: &GameData, home_label: &str, away_label: &str) -> Option<String> {
    let flow = build_flow(game)?;
    let n = flow.jams.len();
    let title = format!("Jam by jam: {home_label} vs {away_label}");
    let mut out = svg_opening(JAM_CHART_HEIGHT, &title);

    let max_margin = flow
        .jams
        .iter()
        .map(|jam| (jam.home_points - jam.away_points).abs())
        .max()
        .unwrap_or(0);
    let bars_mid = (BARS_TOP + BARS_BOTTOM) / 2.0;
    let bars_half = (BARS_BOTTOM - BARS_TOP) / 2.0;
    let slot = PLOT_WIDTH / n as f64;

    write!(
        &mut out,
        r#"<line class="flow-zero" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"#,
        MARGIN_LEFT,
        bars_mid,
        WIDTH - MARGIN_RIGHT,
        bars_mid
    )
    .unwrap();
    write!(
        &mut out,
        r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">0</text>"#,
        MARGIN_LEFT - 6.0,
        bars_mid + 3.0
    )
    .unwrap();
    if max_margin > 0 {
        write!(
            &mut out,
            r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">+{}</text>"#,
            MARGIN_LEFT - 6.0,
            BARS_TOP + 9.0,
            max_margin
        )
        .unwrap();
        write!(
            &mut out,
            r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">-{}</text>"#,
            MARGIN_LEFT - 6.0,
            BARS_BOTTOM,
            max_margin
        )
        .unwrap();
    }

    let bar_width = (slot * 0.62).clamp(1.0, 12.0);
    for (index, jam) in flow.jams.iter().enumerate() {
        let margin = jam.home_points - jam.away_points;
        if margin == 0 {
            continue;
        }
        let center_x = MARGIN_LEFT + (index as f64 + 0.5) * slot;
        let y = bars_mid - (margin as f64 / max_margin as f64) * bars_half;
        if margin > 0 {
            write!(
                &mut out,
                r#"<rect class="flow-bar-home" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
                center_x - bar_width / 2.0,
                y,
                bar_width,
                bars_mid - y
            )
            .unwrap();
        } else {
            write!(
                &mut out,
                r#"<rect class="flow-bar-away" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
                center_x - bar_width / 2.0,
                bars_mid,
                bar_width,
                y - bars_mid
            )
            .unwrap();
        }
    }

    for top in [LEAD_HOME_TOP, LEAD_AWAY_TOP] {
        write!(
            &mut out,
            r#"<rect class="flow-strip-bg" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
            MARGIN_LEFT, top, PLOT_WIDTH, LEAD_ROW_HEIGHT
        )
        .unwrap();
    }
    let strip_label_y = (LEAD_HOME_TOP + LEAD_AWAY_TOP + LEAD_ROW_HEIGHT) / 2.0 + 3.0;
    write!(
        &mut out,
        r#"<text class="flow-label" x="{:.1}" y="{:.1}" text-anchor="end">Lead</text>"#,
        MARGIN_LEFT - 6.0,
        strip_label_y
    )
    .unwrap();

    let cell_width = (slot - 1.0).max(1.0);
    for (index, jam) in flow.jams.iter().enumerate() {
        let x = MARGIN_LEFT + index as f64 * slot + 0.5;
        if jam.home_lead {
            write!(
                &mut out,
                r#"<rect class="flow-lead-home" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
                x,
                LEAD_HOME_TOP + 1.0,
                cell_width,
                LEAD_ROW_HEIGHT - 2.0
            )
            .unwrap();
        }
        if jam.away_lead {
            write!(
                &mut out,
                r#"<rect class="flow-lead-away" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
                x,
                LEAD_AWAY_TOP + 1.0,
                cell_width,
                LEAD_ROW_HEIGHT - 2.0
            )
            .unwrap();
        }
    }

    write_period_boundaries(
        &mut out,
        &flow,
        n,
        BARS_TOP,
        LEAD_AWAY_TOP + LEAD_ROW_HEIGHT,
        BARS_TOP - 4.0,
    );
    write_jam_axis(
        &mut out,
        &flow,
        n,
        LEAD_AWAY_TOP + LEAD_ROW_HEIGHT,
        JAM_LABEL_Y,
    );
    write_jam_hover_targets(
        &mut out,
        &flow,
        n,
        BARS_TOP,
        LEAD_AWAY_TOP + LEAD_ROW_HEIGHT,
        home_label,
        away_label,
    );
    out.push_str("</svg>");
    Some(out)
}

fn svg_opening(height: f64, label: &str) -> String {
    let label = escape(label);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {height}" role="img" aria-label="{label}"><title>{label}</title>"#
    )
}

fn x_at(index: usize, jam_count: usize) -> f64 {
    MARGIN_LEFT + PLOT_WIDTH * (index as f64 / jam_count as f64)
}

/// Draws the vertical period boundaries. The first one is labelled "Halftime"
/// for a standard two-period game; jam numbers restart after it.
fn write_period_boundaries(
    out: &mut String,
    flow: &Flow,
    jam_count: usize,
    top: f64,
    bottom: f64,
    label_y: f64,
) {
    for (index, boundary) in flow.boundaries.iter().enumerate() {
        let x = x_at(*boundary, jam_count);
        write!(
            out,
            r#"<line class="flow-halftime" x1="{x:.1}" y1="{top:.1}" x2="{x:.1}" y2="{bottom:.1}"/>"#
        )
        .unwrap();
        if index == 0 && flow.period_lengths.len() == 2 {
            write!(
                out,
                r#"<text class="flow-label" x="{x:.1}" y="{label_y:.1}" text-anchor="middle">Halftime</text>"#
            )
            .unwrap();
        }
    }
}

/// Sparse jam labels. Jam numbers restart each period, so each label includes
/// the period number.
fn write_jam_axis(out: &mut String, flow: &Flow, jam_count: usize, tick_top: f64, label_y: f64) {
    let max_jam = flow.jams.iter().map(|jam| jam.number).max().unwrap_or(0);
    let step = tick_step(max_jam);
    for (index, jam) in flow.jams.iter().enumerate() {
        if jam.number == 0 || jam.number % step != 0 {
            continue;
        }
        let x = x_at(index + 1, jam_count);
        write!(
            out,
            r#"<line class="flow-axis" x1="{x:.1}" y1="{tick_top:.1}" x2="{x:.1}" y2="{:.1}"/>"#,
            tick_top + 3.0
        )
        .unwrap();
        write!(
            out,
            r#"<text class="flow-label" x="{x:.1}" y="{label_y:.1}" text-anchor="middle">P{} J{}</text>"#,
            jam.period, jam.number
        )
        .unwrap();
    }
}

/// Transparent targets over each jam's column provide native hover tooltips
/// via SVG `<title>`, with no JavaScript. `top` and `bottom` are the vertical
/// extent of the chart area the target should cover.
fn write_jam_hover_targets(
    out: &mut String,
    flow: &Flow,
    jam_count: usize,
    top: f64,
    bottom: f64,
    home_label: &str,
    away_label: &str,
) {
    for index in 0..flow.jams.len() {
        let x0 = x_at(index, jam_count);
        let x1 = x_at(index + 1, jam_count);
        let title = escape(&jam_title(flow, index, home_label, away_label));
        write!(
            out,
            r#"<rect class="flow-jam-hover" x="{x0:.1}" y="{top:.1}" width="{:.1}" height="{:.1}" fill="none" pointer-events="all"><title>{title}</title></rect>"#,
            x1 - x0,
            bottom - top
        )
        .unwrap();
    }
}

/// Chooses a 1/2/5/10-style step that yields roughly eight labelled jams per
/// period.
fn tick_step(max_jam: u16) -> u16 {
    let target = max_jam as f64 / 8.0;
    for candidate in [1u16, 2, 5, 10, 20, 50, 100] {
        if target <= candidate as f64 {
            return candidate;
        }
    }
    200
}

fn nice_step(raw: f64) -> f64 {
    if raw <= 0.0 {
        return 1.0;
    }
    let power = 10f64.powf(raw.log10().floor());
    let normalized = raw / power;
    let multiplier = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    multiplier * power
}

fn polyline(points: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (index, (x, y)) in points.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        write!(&mut out, "{x:.1},{y:.1}").unwrap();
    }
    out
}

fn polygon_path(points: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (index, (x, y)) in points.iter().enumerate() {
        out.push(if index == 0 { 'M' } else { 'L' });
        write!(&mut out, "{x:.1},{y:.1}").unwrap();
    }
    out.push('Z');
    out
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(character),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Jam, JamSide, Period, Skater, TeamData, Venue};

    fn side(score: i16, lead: bool) -> JamSide {
        JamSide {
            jammer: None,
            star_pass_jammer: None,
            lead,
            lost: false,
            called: false,
            injury: false,
            no_pivot: false,
            score,
            lineup: vec![],
        }
    }

    fn jam(number: u16, home: i16, away: i16, home_lead: bool, away_lead: bool) -> Jam {
        Jam {
            number,
            home: side(home, home_lead),
            away: side(away, away_lead),
        }
    }

    fn game(periods: Vec<Vec<Jam>>) -> GameData {
        GameData {
            version: "test".into(),
            venue: Venue {
                name: None,
                city: None,
                state: None,
            },
            tournament: None,
            host_league: None,
            home: TeamData {
                league: None,
                team: Some("Home".into()),
                color: None,
                skaters: vec![],
            },
            away: TeamData {
                league: None,
                team: Some("Away".into()),
                color: None,
                skaters: vec![],
            },
            periods: periods
                .into_iter()
                .enumerate()
                .map(|(index, jams)| Period {
                    number: (index + 1) as u8,
                    jams,
                })
                .collect(),
            penalties: vec![],
            game_summary: None,
            home_score: 0,
            away_score: 0,
        }
    }

    #[test]
    fn flows_flatten_periods_and_keep_a_boundary() {
        // Jam numbers restart in period 2.
        let game = game(vec![
            vec![jam(1, 4, 0, true, false), jam(2, 0, 3, false, true)],
            vec![jam(1, 5, 0, true, false), jam(2, 1, 2, false, true)],
        ]);
        let flow = build_flow(&game).unwrap();
        assert_eq!(flow.home_cum, vec![0, 4, 4, 9, 10]);
        assert_eq!(flow.away_cum, vec![0, 0, 3, 3, 5]);
        assert_eq!(flow.period_lengths, vec![2, 2]);
        assert_eq!(flow.boundaries, vec![2]);
    }

    #[test]
    fn no_jams_produces_no_charts() {
        let game = game(vec![vec![]]);
        assert!(score_progression_svg(&game, "Home", "Away").is_none());
        assert!(jam_margin_svg(&game, "Home", "Away").is_none());
    }

    #[test]
    fn score_chart_marks_halftime_and_period_local_jam_labels() {
        let game = game(vec![
            vec![jam(1, 0, 4, false, true), jam(2, 5, 0, true, false)],
            vec![jam(1, 0, 3, false, true), jam(2, 5, 0, true, false)],
        ]);
        let svg = score_progression_svg(&game, "Home", "Away").unwrap();
        assert!(svg.contains(">Halftime</text>"));
        assert!(svg.contains("flow-halftime"));
        assert!(svg.contains(">P1 J1</text>"));
        assert!(svg.contains(">P1 J2</text>"));
        assert!(svg.contains(">P2 J1</text>"));
        assert!(svg.contains(">P2 J2</text>"));
        assert!(svg.contains(r#"class="flow-line-home""#));
        assert!(svg.contains(r#"class="flow-line-away""#));
        assert!(svg.contains(r#"class="flow-area-home""#));
        assert!(svg.contains(r#"class="flow-area-away""#));
    }

    #[test]
    fn single_period_has_no_halftime_marker() {
        let game = game(vec![vec![jam(1, 4, 0, true, false)]]);
        let svg = score_progression_svg(&game, "Home", "Away").unwrap();
        assert!(!svg.contains("flow-halftime"));
        assert!(!svg.contains("Halftime"));
    }

    #[test]
    fn jam_chart_encodes_margins_and_lead_rows() {
        let game = game(vec![vec![
            jam(1, 4, 0, true, false),
            jam(2, 0, 3, false, true),
            jam(3, 2, 2, false, false),
        ]]);
        let svg = jam_margin_svg(&game, "Home", "Away").unwrap();
        assert!(svg.contains(r#"class="flow-bar-home""#));
        assert!(svg.contains(r#"class="flow-bar-away""#));
        assert!(svg.contains(r#"class="flow-lead-home""#));
        assert!(svg.contains(r#"class="flow-lead-away""#));
        // 1 home margin bar and 1 away margin bar; the 2-2 jam has no bar.
        assert_eq!(svg.matches(r#"class="flow-bar-home""#).count(), 1);
        assert_eq!(svg.matches(r#"class="flow-bar-away""#).count(), 1);
    }

    #[test]
    fn jam_hover_text_includes_totals_and_jammers() {
        let mut game = game(vec![vec![
            jam(1, 4, 0, true, false),
            jam(2, 0, 3, false, true),
        ]]);
        game.home.skaters = vec![
            Skater {
                number: "12".into(),
                name: "Alice".into(),
            },
            Skater {
                number: "11".into(),
                name: "Bob".into(),
            },
        ];
        game.away.skaters = vec![Skater {
            number: "7".into(),
            name: "Carol".into(),
        }];
        game.periods[0].jams[0].home.jammer = Some("12".into());
        game.periods[0].jams[0].home.star_pass_jammer = Some("11".into());
        game.periods[0].jams[0].away.jammer = Some("7".into());
        game.periods[0].jams[1].home.jammer = Some("11".into());
        game.periods[0].jams[1].away.jammer = Some("7".into());

        let score_svg = score_progression_svg(&game, "Home Team", "Away Team").unwrap();
        assert!(score_svg.contains(
            "P1 J1 — Total: Home Team 4–0 Away Team — Jam: 4–0 — Home jammer: 12 Alice → 11 Bob — Away jammer: 7 Carol"
        ));
        assert!(score_svg.contains(
            "P1 J2 — Total: Home Team 4–3 Away Team — Jam: 0–3 — Home jammer: 11 Bob — Away jammer: 7 Carol"
        ));
        assert_eq!(score_svg.matches(r#"class="flow-jam-hover""#).count(), 2);

        let jam_svg = jam_margin_svg(&game, "Home Team", "Away Team").unwrap();
        assert!(jam_svg.contains("P1 J2 — Total: Home Team 4–3 Away Team — Jam: 0–3"));
        assert_eq!(jam_svg.matches(r#"class="flow-jam-hover""#).count(), 2);
    }

    #[test]
    fn chart_titles_escape_team_names() {
        let game = game(vec![vec![jam(1, 4, 0, true, false)]]);
        let svg = score_progression_svg(&game, "Home & Away <script>", "Other \"Team\"").unwrap();
        assert!(svg.contains("Home &amp; Away &lt;script&gt;"));
        assert!(!svg.contains("<script>"));
        assert!(svg.contains("Other &quot;Team&quot;"));
    }
}
