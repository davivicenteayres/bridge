import CoreGraphics
import Foundation
let main = CGMainDisplayID()
let all = (CGDisplayCopyAllDisplayModes(main, nil) as? [CGDisplayMode]) ?? []
guard let best = all.first(where: { $0.width == 1600 && $0.height == 900 }) else { print("sem 1600x900"); exit(1) }
var change: CGDisplayConfigRef?
CGBeginDisplayConfiguration(&change)
CGConfigureDisplayWithDisplayMode(change, main, best, nil)
print("ESCOLHI \(best.width)x\(best.height): \(CGCompleteDisplayConfiguration(change, .forSession) == .success)")
