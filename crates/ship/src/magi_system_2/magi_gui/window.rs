use std::{path::Path, thread, time::Duration};

use crossbeam_channel::Receiver;

use sdl3::{event::Event, keyboard::Keycode};

use crate::magi_system_2::magi_gui::snapshot::DecisionSnapshot;

use super::renderer::render_snapshot;

/// Main window responsible for displaying the MAGI decision monitor.
///
/// The window receives decision snapshots through a channel and renders
/// the most recent available snapshot. It also handles window events,
/// including requests to close the application.
pub struct MagiWindow {
    /// Channel receiver used to obtain decision snapshots from the MAGI controller.
    receiver: Receiver<DecisionSnapshot>,
}

impl MagiWindow {
    /// Creates a new MAGI monitor window.
    ///
    /// The window is initialized with the receiver through which it obtains
    /// decision snapshots. SDL3 resources are initialized later, when
    /// [`run`](Self::run) is called.
    ///
    /// # Arguments
    ///
    /// * `receiver` - Channel receiver supplying decision snapshots.
    ///
    /// # Returns
    ///
    /// A new `MagiWindow` instance.
    pub fn new(receiver: Receiver<DecisionSnapshot>) -> Self {
        Self { receiver }
    }

    /// Initializes SDL3 and runs the MAGI decision-monitor event loop.
    ///
    /// This method initializes the video and font subsystems, loads the
    /// configured font, creates the resizable application window, and
    /// continuously processes events and renders the latest received snapshot.
    ///
    /// The font path can be customized through the `MAGI_FONT` environment
    /// variable. If it is not set, the method attempts to use the standard
    /// DejaVu Sans font paths on Arch Linux and Debian-based Linux systems.
    ///
    /// The event loop terminates when the user closes the window or presses
    /// the Escape key.
    ///
    /// Only the most recent pending snapshot is rendered in each iteration.
    /// This prevents outdated snapshots from accumulating in the display
    /// queue when updates arrive faster than they can be rendered.
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` when the window is closed normally, or an error
    /// containing the SDL3 error description if initialization, resource
    /// creation, or rendering fails.
    pub fn run(self) -> Result<(), String> {
        // Initialize the SDL3 library and its video subsystem.
        let sdl = sdl3::init().map_err(|e| e.to_string())?;

        let video = sdl.video().map_err(|e| e.to_string())?;

        // Initialize the SDL3_ttf subsystem for font rendering.
        let ttf_context = sdl3::ttf::init().map_err(|e| e.to_string())?;

        // Resolve the font path from the environment or use a system default.
        let font_path = "crates/ship/src/magi_system_2/magi_gui/DejaVuSans.ttf".to_string();

        // Ensure that the selected font file exists before loading it.
        if !Path::new(&font_path).exists() {
            return Err(format!(
                "Font not found: {font_path}. Set MAGI_FONT to a valid .ttf file."
            ));
        }

        let font = ttf_context.load_font(&font_path, 15.0).map_err(|e| e.to_string())?;

        // Create the resizable application window.
        let window = video
            .window("MAGI SYSTEM // DECISION MONITOR", 1440, 900)
            .position_centered()
            .resizable()
            .build()
            .map_err(|e| e.to_string())?;

        // Convert the SDL3 window into a canvas used for rendering.
        let mut canvas = window.into_canvas();

        let mut event_pump = sdl.event_pump().map_err(|e| e.to_string())?;

        // Store the latest received snapshot for rendering.
        let mut latest_snapshot: Option<DecisionSnapshot> = None;

        'running: loop {
            // Process pending window and keyboard events.
            for event in event_pump.poll_iter() {
                match event {
                    Event::Quit { .. } => {
                        break 'running;
                    }

                    Event::KeyDown {
                        keycode: Some(Keycode::Escape),
                        ..
                    } => {
                        break 'running;
                    }

                    _ => {}
                }
            }

            // Drain the receiver queue and retain only the newest snapshot.
            while let Ok(snapshot) = self.receiver.try_recv() {
                latest_snapshot = Some(snapshot);
            }

            // Render the most recent snapshot, if one has been received.
            if let Some(snapshot) = &latest_snapshot {
                render_snapshot(&mut canvas, &font, snapshot)?;
            } else {
                // Display a plain background until the first snapshot arrives.
                canvas.set_draw_color(sdl3::pixels::Color::RGB(12, 15, 22));

                canvas.clear();
            }

            // Present the completed frame on the window.
            canvas.present();

            // Limit the update frequency to avoid continuously consuming CPU.
            thread::sleep(Duration::from_millis(16));
        }

        Ok(())
    }
}
