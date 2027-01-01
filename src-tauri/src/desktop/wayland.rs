//! Local session bus only. An optional GNOME or KWin adapter supplies global
//! logical coordinates. No output coordinates, window names or input history.
use super::{Point, Sample};
use crate::Shared;
use gio::{glib::variant::ToVariant, BusNameOwnerFlags, BusType, DBusNodeInfo};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
static LAST: Mutex<Option<(Instant, Sample)>> = Mutex::new(None);
const NAME: &str = "local.pointcat.Desktop";
const XML: &str = r#"<node><interface name="local.pointcat.Desktop">
<method name="Active"><arg type="b" direction="out"/></method>
<method name="Pointer"><arg type="s" direction="in"/></method>
<method name="Toggle"/></interface></node>"#;
pub fn register(app: AppHandle) {
    gio::bus_own_name(
        BusType::Session,
        NAME,
        BusNameOwnerFlags::DO_NOT_QUEUE,
        move |bus, _| {
            let xml = DBusNodeInfo::for_xml(XML).unwrap();
            let interface = xml.lookup_interface(NAME).unwrap();
            let handle = app.clone();
            let result = bus
                .register_object("/local/pointcat/Desktop", &interface)
                .method_call(move |_, _, _, _, method, params, reply| {
                    let paused = handle.state::<Shared>().lock().unwrap().paused;
                    match method {
                        "Active" => {
                            reply.return_value(Some(&(!paused,).to_variant()));
                            return;
                        }
                        "Toggle" => super::toggle(&handle),
                        "Pointer" if !paused => {
                            if let Some((value,)) = params.get::<(String,)>() {
                                receive(&value);
                            }
                        }
                        _ => {}
                    }
                    reply.return_value(None);
                })
                .build();
            if let Err(e) = result {
                super::log(e)
            }
        },
        |_, _| {},
        |_, _| super::log("Wayland integration not available"),
    );
}
fn receive(value: &str) {
    if value.len() > 96 {
        return;
    }
    let Ok([x, y, buttons, wheel]) = serde_json::from_str::<[i32; 4]>(value) else {
        return;
    };
    if x.unsigned_abs() > 100000 || y.unsigned_abs() > 100000 || !(0..=7).contains(&buttons) {
        return;
    }
    let mut slot = LAST.lock().unwrap();
    let old = slot.map(|(_, sample)| sample).unwrap_or_default();
    let buttons = buttons as u8;
    *slot = Some((
        Instant::now(),
        Sample {
            p: Point { x, y },
            buttons,
            pressed: old.pressed | (buttons & !old.buttons),
            wheel: old.wheel.saturating_add(wheel.clamp(-1200, 1200)),
        },
    ));
}
pub fn sample(dpi: f64) -> Option<Sample> {
    let mut slot = LAST.lock().unwrap();
    let (when, latest) = slot.as_mut()?;
    if when.elapsed() > Duration::from_secs(2) {
        *slot = None;
        return None;
    }
    let mut data = *latest;
    latest.wheel = 0;
    latest.pressed = 0;
    data.p.x = (f64::from(data.p.x) * dpi).round() as i32;
    data.p.y = (f64::from(data.p.y) * dpi).round() as i32;
    Some(data)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_coordinates_and_consumes_edges_once() {
        receive("[1,2,8,3]");
        assert!(sample(1.).is_none());
        receive("[-25,600,1,0]");
        receive("[-25,600,0,-120]");
        let a = sample(2.).unwrap();
        assert_eq!((a.p.x, a.p.y, a.pressed, a.wheel), (-50, 1200, 1, -120));
        let b = sample(2.).unwrap();
        assert_eq!((b.pressed, b.wheel), (0, 0));
    }
}
