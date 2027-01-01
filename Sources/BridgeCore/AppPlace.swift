import Darwin
import Foundation

public enum AppPlace {
    public static func goesAway(_ app: URL) -> Bool {
        var disk = statfs()
        return statfs(app.path, &disk) == 0 && disk.f_flags & UInt32(MNT_RDONLY) != 0
    }
}
