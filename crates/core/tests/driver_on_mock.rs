//! What the driver itself refuses, whatever the loop does.

mod common;

use common::{action, approve, click_send, mock, policy, scope};
use contract::*;
use driver_mock::MockDriver;
use policy::*;

#[test]
fn a_refused_action_id_is_spent() {
    let mut driver = mock();
    let seen = driver.observe(&scope()).unwrap();
    let approved = approve(&mut policy(Mode::Act), &seen, click_send(&seen));
    driver.elements[1].enabled = false;
    assert!(driver.act(&approved).is_err());
    driver.elements[1].enabled = true;
    assert!(matches!(
        driver.act(&approved),
        Err(DriverError::Rejected(Reject::Duplicate))
    ));
}

#[test]
fn driver_never_returns_a_secret_value() {
    let mut driver = mock();
    driver.elements[0].secret = true;
    driver.elements[0].value = Some("hunter2".into());
    let seen = driver.observe(&scope()).unwrap();
    assert_eq!(seen.elements[0].value, None);
}

#[test]
fn driver_refuses_a_key_press_after_focus_moves() {
    let mut driver = mock();
    driver.elements[0].focused = true;
    let seen = driver.observe(&scope()).unwrap();
    let tab = ActionKind::PressKey {
        key: Key::Tab,
        ctrl: false,
        alt: false,
        shift: false,
    };
    let press = action(
        &seen,
        0,
        tab,
        Expectation::Present(Role::Button, "x".into()),
    );
    let approved = approve(&mut policy(Mode::Act), &seen, press);
    driver.elements[0].focused = false;
    assert!(matches!(
        driver.act(&approved),
        Err(DriverError::Rejected(Reject::NotFocused))
    ));
}

/// Observe and approve a click, change the screen, then ask the driver to act.
fn act_after(change: impl FnOnce(&mut MockDriver)) -> Reject {
    let mut driver = mock();
    let seen = driver.observe(&scope()).unwrap();
    let approved = approve(&mut policy(Mode::Act), &seen, click_send(&seen));
    change(&mut driver);
    match driver.act(&approved) {
        Err(DriverError::Rejected(why)) => {
            assert!(driver.performed.is_empty() || why == Reject::Duplicate);
            why
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn driver_refuses_a_changed_screen() {
    assert_eq!(
        act_after(|d| d.window.title = "Update now!".into()),
        Reject::WindowChanged
    );
    assert_eq!(
        act_after(|d| d.elements[1].name = "Delete".into()),
        Reject::TargetMismatch
    );
    assert_eq!(
        act_after(|d| d.elements.truncate(1)),
        Reject::UnknownElement
    );
    assert_eq!(
        act_after(|d| d.elements[1].enabled = false),
        Reject::Malformed
    );
    assert_eq!(
        act_after(|d| d.elements[1].secret = true),
        Reject::SecretField
    );
    let newer = |d: &mut MockDriver| {
        d.observe(&scope()).unwrap();
    };
    assert_eq!(act_after(newer), Reject::Stale);
}

#[test]
fn driver_refuses_a_duplicate_action() {
    let mut driver = mock();
    let seen = driver.observe(&scope()).unwrap();
    let approved = approve(&mut policy(Mode::Act), &seen, click_send(&seen));
    driver.act(&approved).unwrap();
    assert!(matches!(
        driver.act(&approved),
        Err(DriverError::Rejected(Reject::Duplicate))
    ));
    assert_eq!(driver.performed.len(), 1);
}

#[test]
fn driver_will_not_read_an_app_outside_the_scope() {
    let result = mock().observe(&AppScope::default());
    assert!(matches!(
        result,
        Err(DriverError::Rejected(Reject::OutOfScope))
    ));
}

/// The policy rates risk from the observation it is given, so the driver must
/// compare the target with its own.
#[test]
fn driver_refuses_an_approval_made_from_a_forged_observation() {
    let mut driver = mock();
    let mut seen = driver.observe(&scope()).unwrap();
    seen.elements[1].role = Role::Tab; // really the "Send" button
    let approved = approve(&mut policy(Mode::Act), &seen, click_send(&seen));
    let result = driver.act(&approved);
    assert!(
        matches!(result, Err(DriverError::Rejected(Reject::TargetMismatch))),
        "{result:?}"
    );
}
