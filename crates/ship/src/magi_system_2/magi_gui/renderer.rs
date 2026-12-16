use sdl3::{pixels::Color, rect::Rect, render::Canvas, ttf::Font, video::Window};

use crate::magi_system_2::magi_gui::snapshot::DecisionSnapshot;

use super::{colors, panels::render_magi_panel};

type WindowCanvas = Canvas<Window>;

/// Renders a text string onto the window canvas.
///
/// The text is converted into a blended surface using the specified font
/// and color. The resulting surface is then converted into a texture and
/// copied onto the canvas at the requested position.
///
/// # Arguments
///
/// * `canvas` - Mutable reference to the window canvas.
/// * `font` - Font used to render the text.
/// * `text` - Text content to display.
/// * `x` - Horizontal position of the text's upper-left corner.
/// * `y` - Vertical position of the text's upper-left corner.
/// * `color` - Color applied to the rendered text.
///
/// # Returns
///
/// Returns `Ok(())` if the text is rendered successfully, or an error
/// containing the SDL3 error description if an operation fails.
fn draw_text(
    canvas: &mut WindowCanvas,
    font: &Font<'_>,
    text: &str,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(), String> {
    let surface = font.render(text).blended(color).map_err(|e| e.to_string())?;

    let texture_creator = canvas.texture_creator();

    let texture = texture_creator
        .create_texture_from_surface(&surface)
        .map_err(|e| e.to_string())?;

    let query = texture.query();

    canvas
        .copy(&texture, None, Rect::new(x, y, query.width, query.height))
        .map_err(|e| e.to_string())
}

/// Renders the aggregated decision section of the MAGI monitor.
///
/// This section displays the final decision selected by the MAGI system,
/// the current ship metadata, and the highest-scoring aggregated candidate
/// actions.
///
/// The aggregated candidates are sorted in descending order by score.
/// At most four candidates are displayed.
///
/// # Arguments
///
/// * `canvas` - Mutable reference to the window canvas.
/// * `font` - Font used for all text rendered in this section.
/// * `snapshot` - Decision snapshot containing the aggregated decision,
///   ship state, and candidate evaluations.
/// * `x` - Horizontal position of the section's upper-left corner.
/// * `y` - Vertical position of the section's upper-left corner.
/// * `width` - Width of the section.
/// * `height` - Height of the section.
///
/// # Returns
///
/// Returns `Ok(())` if the section is rendered successfully, or an error
/// containing the SDL3 error description if a drawing operation fails.
fn render_aggregated(
    canvas: &mut WindowCanvas,
    font: &Font<'_>,
    snapshot: &DecisionSnapshot,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<(), String> {
    // Draw the section background and its border.
    canvas.set_draw_color(Color::RGB(23, 28, 38));

    canvas
        .fill_rect(Rect::new(x, y, width, height))
        .map_err(|e| e.to_string())?;

    canvas.set_draw_color(Color::RGB(
        colors::AGGREGATED.0,
        colors::AGGREGATED.1,
        colors::AGGREGATED.2,
    ));

    canvas
        .draw_rect(Rect::new(x, y, width, height))
        .map_err(|e| e.to_string())?;

    // Format the final decision, including its target when one exists.
    let decision = &snapshot.decision;

    let decision_text = match &decision.target {
        Some(target) => {
            format!("{:?} → {:?}", decision.action, target)
        }
        None => format!("{:?}", decision.action),
    };

    draw_text(
        canvas,
        font,
        "AGGREGATED DECISION",
        x + 18,
        y + 14,
        Color::RGB(colors::AGGREGATED.0, colors::AGGREGATED.1, colors::AGGREGATED.2),
    )?;

    draw_text(canvas, font, &decision_text, x + 18, y + 44, Color::RGB(245, 245, 245))?;

    // Display the ship state associated with this decision snapshot.
    let metadata = format!(
        "ROUND {:?}  |  POSITION {:?}  |  HULL {}  |  PHASE {:?}  |  ISLAND {:?}",
        snapshot.round, snapshot.position, snapshot.hull, snapshot.phase, snapshot.current_island,
    );

    draw_text(canvas, font, &metadata, x + 18, y + 82, Color::RGB(160, 170, 185))?;

    // Collect references to the aggregated candidates and sort them
    // without modifying the original evaluation data.
    let mut candidates: Vec<_> = snapshot.evaluation.aggregated.iter().collect();

    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));

    // Render the four highest-scoring aggregated candidates in a row.
    let mut candidate_x = x + 18;
    let candidate_y = y + 112;

    for candidate in candidates.iter().take(4) {
        let label = format!("{:?}: {:.1}%", candidate.candidate.action, candidate.score * 100.0,);

        draw_text(
            canvas,
            font,
            &label,
            candidate_x,
            candidate_y,
            Color::RGB(210, 215, 225),
        )?;

        candidate_x += 260;
    }

    Ok(())
}

/// Renders the complete MAGI decision-monitor interface for a snapshot.
///
/// The interface consists of a header, three individual agent panels,
/// and a section containing the aggregated decision and candidate scores.
///
/// The available window dimensions are used to calculate the panel widths
/// and heights. The three agent panels are arranged horizontally, while
/// the aggregated decision section is positioned underneath them.
///
/// # Arguments
///
/// * `canvas` - Mutable reference to the window canvas.
/// * `font` - Font used throughout the interface.
/// * `snapshot` - Snapshot containing the current MAGI decision and
///   evaluation data for all three agents.
///
/// # Returns
///
/// Returns `Ok(())` if the entire interface is rendered successfully,
/// or an error containing the SDL3 error description if an operation fails.
pub fn render_snapshot(canvas: &mut WindowCanvas, font: &Font<'_>, snapshot: &DecisionSnapshot) -> Result<(), String> {
    // Retrieve the current rendering dimensions.
    let (window_width, window_height) = canvas.output_size().map_err(|e| e.to_string())?;

    // Clear the previous frame using the monitor background color.
    canvas.set_draw_color(Color::RGB(
        colors::BACKGROUND.0,
        colors::BACKGROUND.1,
        colors::BACKGROUND.2,
    ));

    canvas.clear();

    // Render the monitor title and current round.
    draw_text(
        canvas,
        font,
        "MAGI SYSTEM // DECISION MONITOR",
        24,
        18,
        Color::RGB(225, 230, 238),
    )?;

    draw_text(
        canvas,
        font,
        &format!("ROUND {:?}", snapshot.round),
        24,
        48,
        Color::RGB(135, 145, 160),
    )?;

    // Define the layout spacing shared by the three agent panels.
    let margin = 24_i32;
    let gap = 16_i32;

    let panel_width = (window_width as i32 - margin * 2 - gap * 2) / 3;

    let panel_y = 90;
    let footer_height = 170_u32;
    let footer_gap = 18_i32;

    // Calculate the available panel height while enforcing a minimum height.
    let panel_height = (window_height as i32 - panel_y - footer_height as i32 - footer_gap - 24).max(300) as u32;

    // Calculate the horizontal position of each agent panel.
    let x1 = margin;
    let x2 = margin + panel_width + gap;
    let x3 = margin + (panel_width + gap) * 2;

    // Render Melchior's evaluation panel.
    render_magi_panel(
        canvas,
        font,
        "MELCHIOR",
        "AGGRESSIVE",
        Color::RGB(colors::MELCHIOR.0, colors::MELCHIOR.1, colors::MELCHIOR.2),
        &snapshot.evaluation.melchior_detailed,
        x1,
        panel_y,
        panel_width as u32,
        panel_height,
    )?;

    // Render Balthasar's evaluation panel.
    render_magi_panel(
        canvas,
        font,
        "BALTHASAR",
        "NEUTRAL",
        Color::RGB(colors::BALTHASAR.0, colors::BALTHASAR.1, colors::BALTHASAR.2),
        &snapshot.evaluation.balthasar_detailed,
        x2,
        panel_y,
        panel_width as u32,
        panel_height,
    )?;

    // Render Casper's evaluation panel.
    render_magi_panel(
        canvas,
        font,
        "CASPER",
        "DEFENSIVE",
        Color::RGB(colors::CASPER.0, colors::CASPER.1, colors::CASPER.2),
        &snapshot.evaluation.casper_detailed,
        x3,
        panel_y,
        panel_width as u32,
        panel_height,
    )?;

    // Render the aggregated decision section below the three agent panels.
    render_aggregated(
        canvas,
        font,
        snapshot,
        margin,
        panel_y + panel_height as i32 + footer_gap,
        window_width.saturating_sub((margin * 2) as u32),
        footer_height,
    )?;

    Ok(())
}
