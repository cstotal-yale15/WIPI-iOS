import Foundation

/// Save-only cheats for the exact supported game profile. No game data is embedded.
struct Tycoon3SaveData {
    enum Failure: LocalizedError {
        case invalidLayout, invalidValue(String), missing, ambiguous, unsafePath, changed, noBackup, noChanges
        var errorDescription: String? {
            switch self {
            case .invalidLayout: return "지원되는 세이브 구조가 아닙니다. 수정하지 않았습니다."
            case .invalidValue(let label): return "\(label) 입력값의 범위를 확인하세요."
            case .missing: return "zzayo31 세이브를 찾지 못했습니다. 게임에서 저장하고 종료하세요."
            case .ambiguous: return "동일한 세이브 파일이 여러 개 발견되었습니다. 수정하지 않았습니다."
            case .unsafePath: return "안전하지 않거나 접근할 수 없는 저장 경로입니다."
            case .changed: return "세이브가 변경되었습니다. 다시 불러온 뒤 수정하세요."
            case .noBackup: return "복원할 백업이 없습니다."
            case .noChanges: return "변경된 수치가 없습니다."
            }
        }
    }
    enum Field: String, CaseIterable, Identifiable {
        case money, fame, trust, intelligence, stamina, salary
        var id: String { rawValue }
        var label: String {
            switch self {
            case .money: return "소지금"
            case .fame: return "명성"
            case .trust: return "신뢰"
            case .intelligence: return "지력"
            case .stamina: return "체력"
            case .salary: return "급여"
            }
        }
        var offset: Int {
            switch self {
            case .money: return 0x10
            case .fame: return 0x18
            case .trust: return 0x14
            case .intelligence: return 0x5F1
            case .stamina: return 0x6B6
            case .salary: return 0x905
            }
        }
        var employee: Bool { self == .intelligence || self == .stamina || self == .salary }
        var width: Int { employee ? 2 : 4 }
        // Ability ceiling is conservative: highest observed value in the supplied saves, not a proven game limit.
        var maximum: UInt32 { self == .intelligence || self == .stamina ? 400 : 65535 }
    }
    static let employeeCount = 98
    static let playerFields: [Field] = [.money, .fame, .trust]
    static let employeeFields: [Field] = [.intelligence, .stamina, .salary]
    private(set) var bytes: Data

    init(_ bytes: Data) throws {
        // Each of the five adjacent UInt16 arrays has an 8-bit count prefix.
        guard bytes.count >= 0x905 + 2 * Self.employeeCount, bytes.count <= 1_048_576,
              [0x5F0, 0x6B5, 0x77A, 0x83F, 0x904].allSatisfy({ bytes[$0] == UInt8(Self.employeeCount) }) else {
            throw Failure.invalidLayout
        }
        self.bytes = bytes
    }
    func value(_ field: Field, employee index: Int = 0) -> UInt32 {
        precondition(!field.employee || (0..<Self.employeeCount).contains(index))
        let offset = field.offset + (field.employee ? index * 2 : 0)
        return (0..<field.width).reduce(UInt32(0)) { ($0 << 8) | UInt32(bytes[offset + $1]) }
    }
    mutating func set(_ field: Field, value: UInt32, employee index: Int = 0) throws {
        guard value <= field.maximum, !field.employee || (0..<Self.employeeCount).contains(index) else {
            throw Failure.invalidValue(field.label)
        }
        let offset = field.offset + (field.employee ? index * 2 : 0)
        for i in 0..<field.width {
            bytes[offset + i] = UInt8(truncatingIfNeeded: value >> ((field.width - i - 1) * 8))
        }
    }
}

/// Only called from the library, after the emulation thread has been joined.
/// Backups are outside `data` so the Rust namespace migration cannot mistake them for a game namespace.
struct Tycoon3SaveStore {
    let dataDir: URL
    private var backups: URL { dataDir.deletingLastPathComponent().appendingPathComponent("SaveCheatBackups", isDirectory: true) }
    private let fm = FileManager.default
    private let keys: Set<URLResourceKey> = [.isRegularFileKey, .isDirectoryKey, .isSymbolicLinkKey, .fileSizeKey]

    func locate() throws -> URL {
        guard fm.fileExists(atPath: dataDir.path) else { throw Tycoon3SaveData.Failure.missing }
        let root = try dataDir.resourceValues(forKeys: keys)
        guard root.isDirectory == true, root.isSymbolicLink != true else { throw Tycoon3SaveData.Failure.unsafePath }
        var enumerationError: Error?
        guard let entries = fm.enumerator(at: dataDir, includingPropertiesForKeys: Array(keys), options: [.skipsHiddenFiles], errorHandler: { _, error in
            enumerationError = error
            return false
        }) else { throw Tycoon3SaveData.Failure.unsafePath }
        var matches: [URL] = []
        for case let url as URL in entries {
            let values = try url.resourceValues(forKeys: keys)
            if values.isSymbolicLink == true { entries.skipDescendants(); continue }
            if url.lastPathComponent == "zzayo31", values.isRegularFile == true { matches.append(url) }
        }
        if let enumerationError { throw enumerationError }
        guard !matches.isEmpty else { throw Tycoon3SaveData.Failure.missing }
        guard matches.count == 1 else { throw Tycoon3SaveData.Failure.ambiguous }
        return matches[0]
    }
    private func read(_ url: URL) throws -> Tycoon3SaveData {
        let v = try url.resourceValues(forKeys: keys)
        guard v.isRegularFile == true, v.isSymbolicLink != true,
              let size = v.fileSize, size <= 1_048_576 else { throw Tycoon3SaveData.Failure.unsafePath }
        return try Tycoon3SaveData(Data(contentsOf: url))
    }
    func load() throws -> Tycoon3SaveData { try read(locate()) }
    private func backup(_ data: Data) throws {
        try fm.createDirectory(at: backups, withIntermediateDirectories: true)
        let v = try backups.resourceValues(forKeys: keys)
        guard v.isDirectory == true, v.isSymbolicLink != true else { throw Tycoon3SaveData.Failure.unsafePath }
        let file = backups.appendingPathComponent("zzayo31_\(Int64(Date().timeIntervalSince1970 * 1000))_\(UUID().uuidString).bak")
        try data.write(to: file, options: .atomic)
        guard try Data(contentsOf: file) == data else { throw Tycoon3SaveData.Failure.unsafePath }
    }
    func commit(original: Tycoon3SaveData, modified: Tycoon3SaveData, progress: (String) -> Void = { _ in }) throws {
        progress("locate")
        let url = try locate()
        progress("compare_original")
        guard try read(url).bytes == original.bytes else { throw Tycoon3SaveData.Failure.changed }
        guard original.bytes.count == modified.bytes.count else { throw Tycoon3SaveData.Failure.invalidLayout }
        guard original.bytes != modified.bytes else { throw Tycoon3SaveData.Failure.noChanges }
        progress("backup")
        try backup(original.bytes)
        progress("atomic_write")
        try modified.bytes.write(to: url, options: .atomic)
        progress("verify_disk")
        guard try read(url).bytes == modified.bytes else { throw Tycoon3SaveData.Failure.changed }
        progress("verified")
    }
    func restoreLatest(original: Tycoon3SaveData) throws -> Tycoon3SaveData {
        guard fm.fileExists(atPath: backups.path) else { throw Tycoon3SaveData.Failure.noBackup }
        let v = try backups.resourceValues(forKeys: keys)
        guard v.isDirectory == true, v.isSymbolicLink != true else { throw Tycoon3SaveData.Failure.unsafePath }
        let files = try fm.contentsOfDirectory(at: backups, includingPropertiesForKeys: Array(keys), options: [.skipsHiddenFiles])
            .filter { $0.lastPathComponent.hasPrefix("zzayo31_") && $0.pathExtension == "bak" }
            .sorted { $0.lastPathComponent > $1.lastPathComponent }
        guard let latest = files.first else { throw Tycoon3SaveData.Failure.noBackup }
        let previous = try read(latest)
        let url = try locate()
        guard try read(url).bytes == original.bytes else { throw Tycoon3SaveData.Failure.changed }
        // Restore may legitimately replace a different-length save (e.g. after game progress).
        guard original.bytes != previous.bytes else { throw Tycoon3SaveData.Failure.noChanges }
        try backup(original.bytes)
        try previous.bytes.write(to: url, options: .atomic)
        guard try read(url).bytes == previous.bytes else { throw Tycoon3SaveData.Failure.changed }
        return previous
    }
}
