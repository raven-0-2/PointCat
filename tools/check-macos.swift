// Verify that both webviews reach the screen on the macOS runner.
// Inspect only geometry belonging to the launched PointCat process.
import Foundation
import CoreGraphics

guard let pid = Int(CommandLine.arguments.last ?? "") else { exit(2) }
let deadline = Date().addingTimeInterval(30)
while Date() < deadline {
    if kill(pid_t(pid), 0) != 0 { fatalError("PointCat exited during startup") }
    let list = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID)
    let windows = list as? [[String: Any]] ?? []
    let sizes = windows.compactMap { window -> CGSize? in
        guard window[kCGWindowOwnerPID as String] as? Int == pid,
              let bounds = window[kCGWindowBounds as String] as? [String: NSNumber],
              let width = bounds["Width"], let height = bounds["Height"] else { return nil }
        return CGSize(width: width.doubleValue, height: height.doubleValue)
    }
    let cat = sizes.contains { $0.width == 256 && $0.height == 256 }
    let settings = sizes.contains { $0.width >= 460 && $0.height >= 510 }
    if cat && settings {
        print("PointCat overlay and Settings are visible: \(sizes)")
        exit(0)
    }
    Thread.sleep(forTimeInterval: 1)
}
fatalError("The overlay and Settings did not both appear")
