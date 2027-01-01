// KWin exposes cursor position in logical pixels. No keystroke or input hook.
const service = 'local.pointcat.Desktop';
const path = '/local/pointcat/Desktop';
let activeUntil = 0;
let last = '';
const statusTimer = new QTimer();
statusTimer.interval = 550;
function check() {
    callDBus(service, path, service, 'Active', function(active) {
        activeUntil = active === true ? Date.now() + 1000 : 0;
        last = '';
    });
}
function send() {
    if (Date.now() >= activeUntil) return;
    const p = workspace.cursorPos;
    const data = JSON.stringify([Math.round(p.x),Math.round(p.y),0,0]);
    if (last === data) return;
    last = data;
    callDBus(service, path, service, 'Pointer', data);
}
statusTimer.timeout.connect(check);
statusTimer.start();
const frameTimer = new QTimer();
frameTimer.interval = 18;
frameTimer.timeout.connect(send);
frameTimer.start();
registerShortcut('PointCatToggle','Pause or resume PointCat','Ctrl+Alt+C', function() {
    callDBus(service, path, service, 'Toggle');
});
check();
