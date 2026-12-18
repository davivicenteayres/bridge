public enum WallClock {
    public static let slowRunner: Duration = .seconds(60)

    public static let longerThanSlowRunner = "600"

    public static func time<T>(_ work: () async throws -> T) async rethrows -> (value: T, took: Duration) {
        let clock = ContinuousClock()
        let start = clock.now
        let value = try await work()
        return (value, clock.now - start)
    }
}
