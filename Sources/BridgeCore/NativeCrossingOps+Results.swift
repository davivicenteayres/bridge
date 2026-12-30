import Foundation

extension NativeCrossingOps {
    struct Results {
        let onWindows: String
        let onMac: String
        let remote: String
        let local: String
    }

    enum Way {
        case toMac
        case toWindows
    }

    func results(_ file: CrossingFile) -> Results {
        let id = ((file.macPath as NSString).lastPathComponent as NSString).deletingPathExtension
        return Results(
            onWindows: (file.windowsPath as NSString).deletingPathExtension, onMac: (file.macPath as NSString).deletingPathExtension,
            remote: ".kiwibridge/\(id).side", local: "\(scratch)/kb-\(id).side")
    }

    static let step = CrossingStep.moveConversation

    static func onMac<T>(_ work: () throws -> T) throws(CrossingError) -> T {
        do { return try work() } catch { throw .failed(step, "os resultados guardados da conversa, no Mac: \(error)") }
    }

    static func onWindows(_ problem: WindowsFiles.Problem?) throws(CrossingError) {
        if let problem { throw .failed(step, "os resultados guardados da conversa, no Windows: \(problem)") }
    }

    func trees(_ r: Results) async throws(CrossingError) -> (windows: SideTree, mac: SideTree) {
        switch await windows.sideTree(r.onWindows) {
        case .failure(let problem): throw .failed(Self.step, "os resultados guardados da conversa, no Windows: \(problem)")
        case .success(let there): return (there, try Self.onMac { try SideFolder.tree(r.onMac) })
        }
    }

    func carryResults(_ file: CrossingFile, _ way: Way, replacing: Bool = true) async throws(CrossingError) -> [String] {
        let r = results(file)
        let (there, here) = try await trees(r)
        let (from, to) = way == .toMac ? (there, here) : (here, there)
        let list = from.missing(from: to, replacing: replacing)
        guard !list.isEmpty else { return [] }
        do throws(CrossingError) {
            switch way {
            case .toMac:
                try Self.onWindows(await windows.sidePack(r.onWindows, list, to: r.remote))
                switch await windows.download(r.remote, to: r.local, replace: true) {
                case .failure(let problem): try Self.onWindows(problem)
                case .success(nil): try Self.onWindows(.missing(r.remote))
                case .success: break
                }
                try Self.onMac { try SideFolder.unpack(r.local, list, into: r.onMac) }
            case .toWindows:
                try Self.onMac { try SideFolder.pack(r.onMac, list, to: r.local) }
                try Self.onWindows(await windows.upload(r.local, to: r.remote, replace: true))
                try Self.onWindows(await windows.sideUnpack(r.remote, list, into: r.onWindows))
            }
        } catch {
            await sweep(r)
            throw error
        }
        await sweep(r)
        return list.map(\.path).filter { !to.has($0) }
    }

    private func sweep(_ r: Results) async {
        try? FileManager.default.removeItem(atPath: r.local)
        _ = await windows.remove(r.remote)
    }

    func dropResults(_ file: CrossingFile, _ paths: [String], after way: Way) async {
        guard !paths.isEmpty else { return }
        let r = results(file)
        switch way {
        case .toMac: try? SideFolder.clear(r.onMac, paths)
        case .toWindows: _ = await windows.sideClear(r.onWindows, paths)
        }
    }

    func leaveResults(_ file: CrossingFile, after way: Way) async -> String? {
        let r = results(file)
        let (folder, computer) = way == .toMac ? ("~/\(r.onWindows)", "Windows") : (r.onMac, "Mac")
        do throws(CrossingError) {
            let (there, here) = try await trees(r)
            let (from, to) = way == .toMac ? (there, here) : (here, there)
            let arrived = from.files.map(\.path).filter(to.has)
            switch way {
            case .toMac: if !arrived.isEmpty { try Self.onWindows(await windows.sideClear(r.onWindows, arrived)) }
            case .toWindows: try Self.onMac { try SideFolder.clear(r.onMac, arrived) }
            }
            let left = from.files.count - arrived.count + from.skipped.count
            guard left > 0 else { return nil }
            return
                "\(left == 1 ? "1 arquivo guardado" : "\(left) arquivos guardados") da conversa não \(left == 1 ? "atravessou" : "atravessaram") (atalho ou nome que o outro computador não aceita): \(left == 1 ? "ficou" : "ficaram") em \(folder), no \(computer)."
        } catch {
            return "Os resultados guardados da conversa ficaram também em \(folder), no \(computer) (\(error))."
        }
    }
}
