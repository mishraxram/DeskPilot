//! The AT-SPI part of the spike.

use std::error::Error;
use std::time::{Duration, Instant};

use atspi::proxy::accessible::{AccessibleProxy, ObjectRefExt};
use atspi::proxy::component::ComponentProxy;
use atspi::zbus;
use atspi::{AccessibilityConnection, CoordType, ObjectRefOwned, Role};

// shortcut: fixed caps and no D-Bus timeout; the real driver needs both as settings.
const MAX_NODES: usize = 5000;
const MAX_DEPTH: usize = 40;

type Failure = Box<dyn Error>;

struct Button {
    role: Role,
    name: String,
    rect: (i32, i32, i32, i32),
}

/// Reads the app's buttons `runs` times and prints the count and the p50 and p95 times.
pub async fn run() -> Result<(), Failure> {
    let mut args = std::env::args().skip(1);
    let wanted = args.next().ok_or("usage: x11-tree <app-name> [runs]")?;
    let runs: usize = args.next().map_or(Ok(10), |text| text.parse())?;
    if runs == 0 {
        return Err("runs must be 1 or more".into());
    }

    let bus = AccessibilityConnection::new().await?;
    let app = find_app(&bus, &wanted).await?;

    let mut times = Vec::new();
    let mut first_count = None;
    for run in 1..=runs {
        let start = Instant::now();
        let (nodes, buttons) = walk(bus.connection(), app.clone()).await?;
        times.push(start.elapsed());

        match first_count {
            None => {
                for button in &buttons {
                    println!("{:?} {:?} {:?}", button.role, button.name, button.rect);
                }
                println!("nodes: {nodes}, buttons: {}", buttons.len());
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

/// Finds the app on the accessibility bus by name, ignoring case.
async fn find_app(bus: &AccessibilityConnection, wanted: &str) -> Result<ObjectRefOwned, Failure> {
    let desktop = bus.root_accessible_on_registry().await?;
    let mut seen = Vec::new();
    for app in desktop.get_children().await? {
        if app.is_null() {
            continue;
        }
        let name = app
            .as_accessible_proxy(bus.connection())
            .await?
            .name()
            .await?;
        if name.eq_ignore_ascii_case(wanted) {
            return Ok(app);
        }
        seen.push(name);
    }
    Err(format!("no app named {wanted:?}; apps on the bus: {seen:?}").into())
}

/// Visits every node under the app, depth first, with a list instead of recursion.
async fn walk(
    bus: &zbus::Connection,
    app: ObjectRefOwned,
) -> Result<(usize, Vec<Button>), Failure> {
    let mut todo = vec![(app, 0)];
    let mut nodes = 0;
    let mut buttons = Vec::new();
    while let Some((object, depth)) = todo.pop() {
        nodes += 1;
        if nodes > MAX_NODES || depth > MAX_DEPTH {
            return Err("the tree is bigger than the spike's caps".into());
        }
        let node = object.as_accessible_proxy(bus).await?;
        let role = node.get_role().await?;
        if matches!(
            role,
            Role::Button | Role::ToggleButton | Role::PushButtonMenu
        ) {
            buttons.push(Button {
                role,
                name: node.name().await?,
                rect: rectangle(bus, &node).await?,
            });
        }
        for child in node.get_children().await?.into_iter().rev() {
            if !child.is_null() {
                todo.push((child, depth + 1));
            }
        }
    }
    Ok((nodes, buttons))
}

/// Asks the node's Component interface for its place on the screen.
async fn rectangle(
    bus: &zbus::Connection,
    node: &AccessibleProxy<'_>,
) -> Result<(i32, i32, i32, i32), Failure> {
    let component = ComponentProxy::builder(bus)
        .destination(node.inner().destination().to_owned())?
        .path(node.inner().path().to_owned())?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await?;
    Ok(component.get_extents(CoordType::Screen).await?)
}

/// Nearest-rank percentile of an already sorted, non-empty list.
fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted[rank - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_uses_nearest_rank() {
        let times: Vec<Duration> = (1..=10).map(Duration::from_millis).collect();
        assert_eq!(percentile(&times, 50), Duration::from_millis(5));
        assert_eq!(percentile(&times, 95), Duration::from_millis(10));
    }
}
