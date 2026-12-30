import Foundation

extension NativeCrossingOps {
    struct Results {
        let onWindows: String
        let onMac: String
        let remote: String
        let local: String
    }

    enum Way: String {
        case toMac = "pro-mac"
        case toWindows = "pro-windows"
    }

    func ledger(_ r: Results, _ way: Way) -> URL {
        carried.appending(path: "\((r.onMac as NSString).lastPathComponent)-\(way.rawValue).json")
    }

    func note(_ files: [SideFile], in url: URL) throws(CrossingError) {
        try Self.onMac {
            try FileManager.default.createDirectory(at: carried, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            try JSONEncoder().encode(files).write(to: url, options: .atomic)
        }
    }

    func noted(in url: URL) -> [SideFile] {
        guard let data = try? Data(contentsOf: url), let files = try? JSONDecoder().decode([SideFile].self, from: data) else { return [] }
        return files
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

    func carryResults(_ file: CrossingFile, _ way: Way, replacing: Bool = true) async throws(CrossingError) -> [SideFile] {
        let r = results(file)
        let (there, here) = try await trees(r)
        let (from, to) = way == .toMac ? (there, here) : (here, there)
        let list = from.missing(from: to, replacing: replacing)
        let arrives = from.files.filter { file in list.contains(file) || to.files.contains { $0.path == file.path && $0.sha == file.sha } }
        guard !list.isEmpty else {
            try note(arrives, in: ledger(r, way))
            return []
        }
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
        try note(arrives, in: ledger(r, way))
        return list.filter { !to.has($0.path) }
    }

    private func sweep(_ r: Results) async {
        try? FileManager.default.removeItem(atPath: r.local)
        _ = await windows.remove(r.remote)
    }

    func dropResults(_ file: CrossingFile, _ list: [SideFile], after way: Way) async {
        guard !list.isEmpty else { return }
        let r = results(file)
        switch way {
        case .toMac: try? SideFolder.clear(r.onMac, list)
        case .toWindows: _ = await windows.sideClear(r.onWindows, list)
        }
    }

    public func leaveResults(_ file: CrossingFile, onWindows: Bool) async -> String? {
        let r = results(file)
        let way = onWindows ? Way.toMac : .toWindows
        let (folder, computer) = onWindows ? ("~/\(r.onWindows)", "Windows") : (r.onMac, "Mac")
        let url = ledger(r, way)
        let arrived = noted(in: url)
        do throws(CrossingError) {
            let before = try await trees(r)
            let source = onWindows ? before.windows : before.mac
            let safe = source.files.filter(arrived.contains)
            if !safe.isEmpty {
                if onWindows { try Self.onWindows(await windows.sideClear(r.onWindows, safe)) } else { try Self.onMac { try SideFolder.clear(r.onMac, safe) } }
            }
            try? FileManager.default.removeItem(at: url)
            let left = source.files.count - safe.count + source.skipped.count
            guard left > 0 else { return nil }
            let many = left > 1
            return
                "\(many ? "\(left) arquivos guardados" : "1 arquivo guardado") da conversa \(many ? "ficaram" : "ficou") em \(folder), no \(computer): \(many ? "mudaram" : "mudou") depois da cópia, ou \(many ? "são atalhos ou têm" : "é um atalho ou tem") um nome ou caminho que o Windows não aceita."
        } catch {
            return "Os resultados guardados da conversa ficaram também em \(folder), no \(computer) (\(error))."
        }
    }
}
