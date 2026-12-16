use sdl3::{pixels::Color, rect::Rect, render::Canvas, ttf::Font, video::Window};

use crate::magi_system_2::scoring::DetailedScoredCandidate;

use super::colors;

type WindowCanvas = Canvas<Window>;

/// Renders a text string onto the MAGI window canvas.
///
/// The text is converted into a blended surface using the supplied font
/// and color. The surface is then converted into a texture and copied
/// onto the canvas at the specified coordinates.
///
/// # Parameters
///
/// - `canvas`: Mutable reference to the window canvas.
/// - `font`: Font used to render the text.
/// - `text`: Text content to display.
/// - `x`: Horizontal position of the text's upper-left corner.
/// - `y`: Vertical position of the text's upper-left corner.
/// - `color`: Color applied to the rendered text.
///
/// # Returns
///
/// `Ok(())` when rendering succeeds, or an SDL3 error description
/// if rendering or copying fails.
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

/// Draws a horizontal bar representing a normalized numerical value.
///
/// The bar consists of a background rectangle and a foreground rectangle
/// whose width is proportional to the supplied value. Values are constrained
/// to the interval `[0.0, 1.0]`. Non-finite values are treated as zero.
///
/// # Parameters
///
/// - `canvas`: Mutable reference to the window canvas.
/// - `x`: Horizontal position of the bar's upper-left corner.
/// - `y`: Vertical position of the bar's upper-left corner.
/// - `width`: Total width of the bar.
/// - `height`: Height of the bar.
/// - `value`: Value determining the proportion of the bar to fill.
/// - `color`: Color used for the filled portion.
///
/// # Returns
///
/// `Ok(())` when both rectangles are drawn successfully, or an SDL3
/// error description if a drawing operation fails.
fn draw_bar(
    canvas: &mut WindowCanvas,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    value: f64,
    color: Color,
) -> Result<(), String> {
    canvas.set_draw_color(Color::RGB(
        colors::BAR_BACKGROUND.0,
        colors::BAR_BACKGROUND.1,
        colors::BAR_BACKGROUND.2,
    ));

    canvas
        .fill_rect(Rect::new(x, y, width, height))
        .map_err(|e| e.to_string())?;

    let normalized = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };

    let filled_width = (width as f64 * normalized) as u32;

    if filled_width > 0 {
        canvas.set_draw_color(color);

        canvas
            .fill_rect(Rect::new(x, y, filled_width, height))
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Creates a readable label for a scored candidate action.
///
/// The label contains the debug representation of the candidate's action.
/// If the candidate has an associated target, its debug representation
/// is appended to the action using an arrow separator.
///
/// # Parameters
///
/// - `candidate`: Scored candidate whose action and target are displayed.
///
/// # Returns
///
/// A formatted string describing the candidate action and, when available,
/// its target.
fn candidate_label(candidate: &DetailedScoredCandidate) -> String {
    let action = format!("{:?}", candidate.candidate.action);

    match &candidate.candidate.target {
        Some(target) => {
            let target = format!("{target:?}");
            format!("{action} → {target}")
        }
        None => action,
    }
}

/// Renders one agent's MAGI decision-monitor panel.
///
/// The panel displays the agent's identity and personality, its highest-scoring
/// candidate actions, and the personality contributions associated with the
/// best candidate.
///
/// Candidate actions are sorted in descending order according to their
/// aggregate scores. At most five candidates are displayed. The number of
/// personality contributions is dynamically limited according to the
/// available vertical space inside the panel.
///
/// # Parameters
///
/// - `canvas`: Mutable reference to the window canvas.
/// - `font`: Font used for all text rendered in the panel.
/// - `name`: Name identifying the MAGI agent.
/// - `role`: Text describing the agent's personality or role.
/// - `accent`: Accent color used for headings, scores, and progress bars.
/// - `candidates`: Scored candidate actions available to the agent.
/// - `x`: Horizontal position of the panel's upper-left corner.
/// - `y`: Vertical position of the panel's upper-left corner.
/// - `width`: Width of the panel.
/// - `height`: Height of the panel.
///
/// # Returns
///
/// `Ok(())` when the panel is rendered successfully, or an SDL3 error
/// description if any drawing operation fails.
pub fn render_magi_panel(
    canvas: &mut WindowCanvas,
    font: &Font<'_>,
    name: &str,
    role: &str,
    accent: Color,
    candidates: &[DetailedScoredCandidate],
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<(), String> {
    // Draw the panel background.
    canvas.set_draw_color(Color::RGB(colors::PANEL.0, colors::PANEL.1, colors::PANEL.2));

    canvas
        .fill_rect(Rect::new(x, y, width, height))
        .map_err(|e| e.to_string())?;

    // Draw the panel outline.
    canvas.set_draw_color(Color::RGB(
        colors::PANEL_BORDER.0,
        colors::PANEL_BORDER.1,
        colors::PANEL_BORDER.2,
    ));

    canvas
        .draw_rect(Rect::new(x, y, width, height))
        .map_err(|e| e.to_string())?;

    // Display the agent name and personality description.
    draw_text(canvas, font, name, x + 16, y + 14, accent)?;

    draw_text(
        canvas,
        font,
        role,
        x + 16,
        y + 42,
        Color::RGB(colors::MUTED_TEXT.0, colors::MUTED_TEXT.1, colors::MUTED_TEXT.2),
    )?;

    let inner_width = width.saturating_sub(32);
    let bar_width = inner_width.saturating_sub(90);

    // Create a separate list of references so candidates can be sorted
    // without modifying the original slice.
    let mut sorted: Vec<&DetailedScoredCandidate> = candidates.iter().collect();

    sorted.sort_by(|a, b| b.score.score.total_cmp(&a.score.score));

    // Render the candidate evaluation section.
    draw_text(
        canvas,
        font,
        "CANDIDATE EVALUATION",
        x + 16,
        y + 78,
        Color::RGB(225, 230, 238),
    )?;

    let mut current_y = y + 108;

    // Display the five highest-scoring candidates.
    for (index, candidate) in sorted.iter().take(5).enumerate() {
        let label = candidate_label(candidate);
        let label: String = label.chars().take(36).collect();

        draw_text(
            canvas,
            font,
            &format!("{}. {}", index + 1, label),
            x + 16,
            current_y,
            Color::RGB(225, 230, 238),
        )?;

        draw_text(
            canvas,
            font,
            &format!("{:.1}%", candidate.score.score * 100.0),
            x + width as i32 - 78,
            current_y,
            accent,
        )?;

        draw_bar(
            canvas,
            x + 16,
            current_y + 22,
            bar_width,
            7,
            candidate.score.score,
            accent,
        )?;

        current_y += 58;
    }

    // Display a placeholder when the agent has no available candidates.
    if sorted.is_empty() {
        draw_text(
            canvas,
            font,
            "No candidates available",
            x + 16,
            current_y,
            Color::RGB(135, 145, 160),
        )?;
    }

    // Position the personality contribution section at a fixed vertical offset.
    current_y = y + 420;

    // Draw a separator between the candidate and contribution sections.
    canvas.set_draw_color(Color::RGB(
        colors::PANEL_BORDER.0,
        colors::PANEL_BORDER.1,
        colors::PANEL_BORDER.2,
    ));

    canvas
        .draw_line((x + 16, current_y - 12), (x + width as i32 - 16, current_y - 12))
        .map_err(|e| e.to_string())?;

    draw_text(
        canvas,
        font,
        "PERSONALITY CONTRIBUTIONS",
        x + 16,
        current_y,
        Color::RGB(225, 230, 238),
    )?;

    current_y += 32;

    // Calculate how many contribution rows fit inside the panel.
    //
    // Each row occupies 43 pixels. Its content extends 26 pixels
    // below its starting position. A 16-pixel bottom margin is preserved.
    let max_contributions = if height >= 494 {
        height.saturating_sub(494) / 43 + 1
    } else {
        0
    } as usize;

    // Show the personality contributions of the highest-scoring candidate.
    if let Some(best) = sorted.first() {
        for contribution in best.score.contributions.iter().take(max_contributions) {
            let trait_name = format!("{:?}", contribution.trait_type);

            draw_text(canvas, font, &trait_name, x + 16, current_y, Color::RGB(190, 200, 215))?;

            draw_text(
                canvas,
                font,
                &format!("{:.2}", contribution.normalized_contribution),
                x + width as i32 - 65,
                current_y,
                accent,
            )?;

            draw_bar(
                canvas,
                x + 16,
                current_y + 20,
                inner_width,
                6,
                contribution.normalized_contribution,
                accent,
            )?;

            current_y += 43;
        }
    } else {
        // No contribution data is available when there are no candidates.
        draw_text(
            canvas,
            font,
            "No contribution data",
            x + 16,
            current_y,
            Color::RGB(135, 145, 160),
        )?;
    }

    Ok(())
}
