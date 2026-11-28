import AppKit
import CoreGraphics
import Darwin
guard CommandLine.arguments.count==2, let pid=pid_t(CommandLine.arguments[1]),pid>0 else {exit(2)}
let until=Date().addingTimeInterval(8)
while Date()<until {
 if let app=NSRunningApplication(processIdentifier:pid),app.isFinishedLaunching {
  let windows=(CGWindowListCopyWindowInfo([.optionAll,.excludeDesktopElements],kCGNullWindowID) as? [[String:Any]]) ?? []
  let ready=windows.contains {w in
   guard w[kCGWindowOwnerPID as String] as? Int == Int(pid),let b=w[kCGWindowBounds as String] as? [String:NSNumber] else {return false}
   return (b["Width"]?.doubleValue ?? 0)>=900 && (b["Height"]?.doubleValue ?? 0)>=600
  }
  if ready && app.activate(options:[.activateAllWindows]) {print("activation_requested true");exit(0)}
 }
 Thread.sleep(forTimeInterval:0.025)
}
exit(1)
