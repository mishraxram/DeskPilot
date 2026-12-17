//! The UI Automation part of the spike.

use std::error::Error;
use std::time::{Duration, Instant};

use uiautomation::UIAutomation;
use uiautomation::types::{ControlType, TreeScope, UIProperty};
use uiautomation::variants::Variant;

/// Reads the window's buttons `runs` times and prints the count and the p50 and p95 times.
pub fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let wanted = args
        .next()
        .ok_or("usage: win-tree <part-of-window-title> [runs]")?
        .to_lowercase();
    let runs: usize = args.next().map_or(Ok(10), |text| text.parse())?;
    if runs == 0 {
        return Err("runs must be 1 or more".into());
    }

    let automation = UIAutomation::new()?;
    let every = automation.create_true_condition()?;
    let window = automation
        .get_root_element()?
        .find_all(TreeScope::Children, &every)?
        .into_iter()
        .find(|window| {
            window
                .get_name()
                .is_ok_and(|name| name.to_lowercase().contains(&wanted))
        })
        .ok_or("no window with that title")?;
    let kind = |control: ControlType| {
        automation.create_property_condition(
            UIProperty::ControlType,
            Variant::from(control as i32),
            None,
        )
    };
    let is_button = automation
        .create_or_condition(kind(ControlType::Button)?, kind(ControlType::SplitButton)?)?;
    let elements = window.find_all(TreeScope::Descendants, &every)?.len();

    let mut times = Vec::new();
    let mut first_count = None;
    for run in 1..=runs {
        let start = Instant::now();
        let mut buttons = Vec::new();
        for button in window.find_all(TreeScope::Descendants, &is_button)? {
            buttons.push((
                button.get_control_type()?,
                button.get_name()?,
                button.get_bounding_rectangle()?,
            ));
        }
        times.push(start.elapsed());

        match first_count {
            None => {
                for (role, name, rect) in &buttons {
                    println!(
                        "{role:?} {name:?} ({}, {}, {}, {})",
                        rect.get_left(),
                        rect.get_top(),
                        rect.get_width(),
                        rect.get_height()
                    );
                }
                println!("elements: {elements}, buttons: {}", buttons.len());
                first_count = Some(buttons.len());
            }
            Some(count) if count != buttons.len() => {
                return Err(format!("run {run}: {} buttons, not {count}", buttons.len()).into());
            }
            Some(_) => {}
        }
    }

    times.sort();
    println!(
        "runs: {runs}, p50: {:?}, p95: {:?}",
        percentile(&times, 50),
        percentile(&times, 95)
    );
    if first_count == Some(0) {
        return Err("no buttons found".into());
    }
    Ok(())
}

/// Nearest-rank percentile of an already sorted, non-empty list.
fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted[rank - 1]
}
