import Foundation

/// Exports only explicitly named diagnostic files. Game packages, saves,
/// resources, unrelated files and earlier ZIP exports are never included.
enum DebugLogArchive {
    enum ArchiveError: LocalizedError {
        case empty, tooLarge, compression, invalidFile
        var errorDescription: String? {
            switch self {
            case .empty: return "저장된 로그가 없습니다. 먼저 로그를 기록하세요."
            case .tooLarge: return "로그가 ZIP 지원 크기를 초과했습니다."
            case .compression: return "로그 압축에 실패했습니다."
            case .invalidFile: return "로그 파일을 읽을 수 없습니다."
            }
        }
    }

    static var directory: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("DebugLogs", isDirectory: true)
    }

    static func isLogName(_ name: String) -> Bool {
        (name.hasPrefix("Tycoon3_Offline_") && name.hasSuffix(".txt")) ||
        (name.hasPrefix("Tycoon3_Stage") && (name.hasSuffix(".csv") || name.hasSuffix(".wmem"))) ||
        (name.hasPrefix("WIPI_Graphics_") && name.hasSuffix(".txt")) ||
        (name.hasPrefix("Watch_") && name.hasSuffix(".json")) ||
        (name.hasPrefix("SavedCheats_") && name.hasSuffix(".json")) ||
        (name.hasPrefix("Tycoon3_Live_") && name.hasSuffix(".json")) ||
        (name.hasPrefix("Tycoon3_Save_") && name.hasSuffix(".json"))
    }

    static func savedFiles(in directory: URL = directory) throws -> [URL] {
        let fm = FileManager.default
        guard fm.fileExists(atPath: directory.path) else { return [] }
        return try fm.contentsOfDirectory(at: directory,
            includingPropertiesForKeys: [.isRegularFileKey, .isSymbolicLinkKey], options: [.skipsHiddenFiles])
            .filter { url in
                guard isLogName(url.lastPathComponent) else { return false }
                let values = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
                return values.isRegularFile == true && values.isSymbolicLink != true
            }.sorted { $0.lastPathComponent < $1.lastPathComponent }
    }

    /// Snapshot the current automatic capture without stopping the local network.
    @discardableResult static func captureOffline(in folder: URL = directory) -> Bool {
        let fm = FileManager.default
        do {
            try fm.createDirectory(at: folder, withIntermediateDirectories: true)
            let temp = folder.appendingPathComponent(".offline_\(UUID().uuidString)")
            defer { try? fm.removeItem(at: temp) }
            guard wipi_tycoon3_offline_probe(2, 0, temp.path) else { return false }
            let url = folder.appendingPathComponent("Tycoon3_Offline_\(UUID().uuidString).txt")
            try fm.moveItem(at: temp, to: url)
            return true
        } catch { return false }
    }

    /// Raw capture files remain private on the device. Only this ZIP is shared.
    static func export(from directory: URL = directory,
                       to destination: URL = FileManager.default.temporaryDirectory) throws -> (URL, Int) {
        _ = captureOffline(in: directory)
        let files = try savedFiles(in: directory)
        guard !files.isEmpty else { throw ArchiveError.empty }
        let fm = FileManager.default
        let folder = destination.appendingPathComponent("WIPI_LogExports", isDirectory: true)
        try fm.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appendingPathComponent("WIPI_DebugLogs_\(Int(Date().timeIntervalSince1970))_\(UUID().uuidString.prefix(8)).zip")
        do { try writeZip(files: files, to: url); return (url, files.count) }
        catch { try? fm.removeItem(at: url); throw error }
    }

    private struct Entry {
        let name: Data
        let crc: UInt32
        let compressed: UInt32
        let original: UInt32
        let offset: UInt32
        let time: UInt16
        let date: UInt16
    }
    private static func u16(_ value: UInt16, _ data: inout Data) {
        var little = value.littleEndian
        withUnsafeBytes(of: &little) { data.append(contentsOf: $0) }
    }
    private static func u32(_ value: UInt32, _ data: inout Data) {
        var little = value.littleEndian
        withUnsafeBytes(of: &little) { data.append(contentsOf: $0) }
    }
    private static func dosDate(_ date: Date) -> (UInt16, UInt16) {
        let c = Calendar(identifier: .gregorian).dateComponents([.year,.month,.day,.hour,.minute,.second], from: date)
        let y = min(2107, max(1980, c.year ?? 1980)) - 1980
        let d = (y << 9) | ((c.month ?? 1) << 5) | (c.day ?? 1)
        let t = ((c.hour ?? 0) << 11) | ((c.minute ?? 0) << 5) | ((c.second ?? 0) / 2)
        return (UInt16(t), UInt16(d))
    }
    private static func writeZip(files: [URL], to url: URL) throws {
        // Standard ZIP32. Explicit bounds avoid silent corruption/overflow.
        guard files.count < Int(UInt16.max) else { throw ArchiveError.tooLarge }
        guard FileManager.default.createFile(atPath: url.path, contents: nil) else { throw ArchiveError.invalidFile }
        let out = try FileHandle(forWritingTo: url)
        defer { try? out.close() }
        var entries: [Entry] = []
        for file in files {
            let values = try file.resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey])
            // Per-record limit controls peak memory; normal graphics logs max 32 MiB.
            guard let size = values.fileSize, size >= 0, size <= 128 * 1024 * 1024 else { throw ArchiveError.tooLarge }
            let input = try Data(contentsOf: file, options: [.mappedIfSafe])
            guard input.count == size else { throw ArchiveError.invalidFile }
            var capacity = wipi_zip_bound(input.count)
            var compressed = Data(count: capacity)
            var crc: UInt32 = 0
            let status = input.withUnsafeBytes { (src: UnsafeRawBufferPointer) in
                compressed.withUnsafeMutableBytes { (dst: UnsafeMutableRawBufferPointer) in
                    wipi_zip_compress(src.bindMemory(to: UInt8.self).baseAddress, input.count,
                                      dst.bindMemory(to: UInt8.self).baseAddress, &capacity, &crc)
                }
            }
            guard status == 0, capacity >= 6, capacity <= compressed.count else { throw ArchiveError.compression }
            compressed.removeSubrange(capacity..<compressed.count)
            // Drop the RFC1950 framing, leaving RFC1951 DEFLATE bytes for ZIP.
            let payload = compressed.subdata(in: 2..<(capacity - 4))
            let name = Data(file.lastPathComponent.utf8)
            let offset = try out.offset()
            guard name.count <= Int(UInt16.max), offset < UInt64(UInt32.max),
                  offset + UInt64(30 + name.count + payload.count) < UInt64(UInt32.max) else { throw ArchiveError.tooLarge }
            let (time, date) = dosDate(values.contentModificationDate ?? Date())
            let e = Entry(name: name, crc: crc, compressed: UInt32(payload.count), original: UInt32(size), offset: UInt32(offset), time: time, date: date)
            var header = Data()
            u32(0x04034b50, &header); u16(20, &header); u16(0x0800, &header); u16(8, &header)
            u16(time, &header); u16(date, &header); u32(e.crc, &header); u32(e.compressed, &header); u32(e.original, &header)
            u16(UInt16(name.count), &header); u16(0, &header); header.append(name)
            try out.write(contentsOf: header); try out.write(contentsOf: payload)
            entries.append(e)
        }
        let centralOffset = try out.offset()
        for e in entries {
            var h = Data()
            u32(0x02014b50, &h); u16(20, &h); u16(20, &h); u16(0x0800, &h); u16(8, &h)
            u16(e.time, &h); u16(e.date, &h); u32(e.crc, &h); u32(e.compressed, &h); u32(e.original, &h)
            u16(UInt16(e.name.count), &h); u16(0, &h); u16(0, &h); u16(0, &h); u16(0, &h)
            u32(0, &h); u32(e.offset, &h); h.append(e.name)
            try out.write(contentsOf: h)
        }
        let end = try out.offset()
        guard end + 22 < UInt64(UInt32.max) else { throw ArchiveError.tooLarge }
        var footer = Data()
        u32(0x06054b50, &footer); u16(0, &footer); u16(0, &footer)
        u16(UInt16(entries.count), &footer); u16(UInt16(entries.count), &footer)
        u32(UInt32(end - centralOffset), &footer); u32(UInt32(centralOffset), &footer); u16(0, &footer)
        try out.write(contentsOf: footer); try out.synchronize()
    }
}
