import SwiftUI
import Foundation

private enum LiveField: UInt32, CaseIterable, Identifiable {
    case money, fame, trust, intelligence, stamina, salary
    var id: UInt32 { rawValue }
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
    var employee: Bool { rawValue >= 3 }
    var count: Int { employee ? 98 : 1 }
    var maximum: UInt32 { switch self { case .intelligence, .stamina: return 400; case .salary: return 32767; default: return 65535 } }
}
private struct LiveSnapshot: Codable {
    let address: UInt32
    let values: [UInt32]
    static func read(_ field: LiveField) -> Self? {
        var address: UInt32 = 0
        var values = [UInt32](repeating: 0, count: field.count)
        let success = values.withUnsafeMutableBufferPointer { buffer in
            wipi_tycoon3_read(field.rawValue, &address, buffer.baseAddress, buffer.count)
        }
        return success ? Self(address: address, values: values) : nil
    }
    func apply(_ field: LiveField, index: Int32, value: UInt32) -> UInt32 {
        values.withUnsafeBufferPointer { buffer in
            wipi_tycoon3_apply(field.rawValue, index, address, buffer.baseAddress, buffer.count, value)
        }
    }
}
private struct LiveReport: Codable {
    let schema: Int
    let operation: String
    let field: String?
    let employeeIndex: Int32?
    let requested: UInt32?
    let result: UInt32?
    let before: [String: LiveSnapshot]
    let after: [String: LiveSnapshot]
    enum CodingKeys: String, CodingKey { case schema, operation, field, employeeIndex, requested, result, before, after }
}

/// Accessed only from the paused, exact-package-hash-gated game cheat menu.
struct Tycoon3LiveCheatView: View {
    @State private var snapshots: [LiveField: LiveSnapshot] = [:]
    @State private var inputs: [LiveField: String] = [:]
    @State private var working = false
    @State private var checkedValues = false
    @State private var allEmployees = false
    @State private var employeeIndex = 0
    @State private var pending: LiveField?
    @State private var confirm = false
    @State private var message = "게임 데이터를 불러온 뒤 현재 수치를 확인하세요."
    @State private var blocked = false

    var body: some View {
        Form {
            Section("주소 자동 탐색 (테스트)") {
                Text("게임을 불러온 뒤 사용하세요. 소지금은 두 실행 로그에서 확인되었습니다. 명성·신뢰·직원 배열은 저장/불러오기 코드에서 찾은 주소이며 실기기 검증 전입니다.").font(.footnote)
                Button("현재 메모리 다시 읽기") { reload() }.disabled(working || blocked)
                Text(message).font(.footnote)
                if working { ProgressView() }
                Toggle("표시된 현재 수치를 게임에서 확인함", isOn: $checkedValues)
                    .disabled(working || snapshots.isEmpty || blocked)
            }
            Section("플레이어") {
                ForEach([LiveField.money, .fame, .trust]) { field in row(field) }
            }
            Section("직원 (98개 데이터 슬롯)") {
                Toggle("전체 직원 일괄 변경", isOn: $allEmployees).disabled(working)
                    .onChange(of: allEmployees) { _ in clearEmployeeInputs() }
                Picker("확인할 직원 번호", selection: $employeeIndex) {
                    ForEach(0..<98, id: \.self) { i in Text("\(i + 1)번").tag(i) }
                }.disabled(working).onChange(of: employeeIndex) { _ in clearEmployeeInputs() }
                ForEach([LiveField.intelligence, .stamina, .salary]) { field in row(field) }
                Text("직원 번호는 게임의 내부 슬롯 순서입니다. 전체 변경에는 미고용 직원도 포함됩니다. 최초 테스트는 개별 직원 변경을 권장합니다.").font(.footnote)
            }
            Section("로그") {
                DebugLogArchiveControls().disabled(working)
            }
        }
        .navigationTitle("짜요3 인게임 치트")
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(working)
        .interactiveDismissDisabled(working)
        .onAppear { if snapshots.isEmpty && !working && !blocked { reload() } }
        .alert("메모리 값을 변경하시겠습니까?", isPresented: $confirm) {
            Button("취소", role: .cancel) { pending = nil }
            Button("적용") { if let field = pending { apply(field) }; pending = nil }
        } message: {
            if let field = pending {
                Text("\(field.label): \(inputs[field] ?? "") / \(field.employee ? (allEmployees ? "전체 98개 슬롯" : "직원 \(employeeIndex + 1)번") : "플레이어")\n게임 내 저장 전까지 세이브 파일은 수정하지 않습니다.")
            }
        }
    }
    private func number(_ field: LiveField) -> UInt32? {
        guard let n = UInt32((inputs[field] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)), n <= field.maximum else { return nil }
        return n
    }
    @ViewBuilder private func row(_ field: LiveField) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            if let snapshot = snapshots[field] {
                let i = field.employee ? employeeIndex : 0
                HStack {
                    Text(field.label).font(.headline)
                    Spacer()
                    Text("현재 \(snapshot.values[i])").monospacedDigit()
                }
                Text(String(format: "주소 0x%08X · %d바이트", snapshot.address + UInt32(i * (field.employee ? 2 : 4)), field.employee ? 2 : 4)).font(.caption.monospaced())
                HStack {
                    TextField("0~\(field.maximum)", text: Binding(get: { inputs[field] ?? "" }, set: { inputs[field] = $0 }))
                        .keyboardType(.numberPad).disabled(working || blocked)
                    Button("적용") { pending = field; confirm = true }
                        .buttonStyle(.bordered)
                        .disabled(working || blocked || !checkedValues || number(field) == nil)
                }
            } else {
                Text("\(field.label): 주소 검증 실패 / 미초기화").foregroundStyle(.secondary)
            }
        }
    }
    private func clearEmployeeInputs() {
        for field in LiveField.allCases where field.employee { inputs.removeValue(forKey: field) }
        checkedValues = false
    }
    nonisolated private static func readAll() -> [LiveField: LiveSnapshot] {
        var result: [LiveField: LiveSnapshot] = [:]
        for field in LiveField.allCases { if let value = LiveSnapshot.read(field) { result[field] = value } }
        return result
    }
    // Read-only diagnostics using the existing generic memory API. Never relax the Rust write guards.
    nonisolated private static func logEmployeeLocator() -> Bool {
        struct Probe: Codable {
            let name: String
            let address: UInt32
            let width: UInt8
            let value: UInt32?
        }
        struct Report: Codable {
            let schema: Int
            let operation: String
            let probes: [Probe]
        }
        var probes: [Probe] = []
        func read(_ name: String, _ address: UInt32, _ width: UInt8 = 4) -> UInt32? {
            var value: UInt32 = 0
            let end = UInt64(address) + UInt64(width)
            let inImage = address >= 0x00100000 && end <= 0x00190000
            let inHeap = address >= 0x40000000 && end <= 0x50000000
            let valid = (inImage || inHeap) && address % UInt32(width) == 0
            let result: UInt32? = valid && wipi_cheat_read(address, width, &value) ? value : nil
            probes.append(Probe(name: name, address: address, width: width, value: result))
            return result
        }
        _ = read("money_root", 0x00176b40)
        _ = read("money_high_word", 0x0017a6e4)
        let table = read("table_root", 0x0017762c)
        let flags = read("flags_root", 0x00177630)
        let sizesSlot = read("sizes_root", 0x00177634)
        let sizes = sizesSlot == 0x00180b20 ? read("sizes_pointer", 0x00180b20) : nil
        for i in 0..<5 {
            let tag = "array_\(i)"
            let root = UInt32(0x001768f0 + 4 * i)
            let slot = UInt32(0x0017527c + 4 * i)
            guard read(tag + "_root", root) == slot,
                  let handle = read(tag + "_handle", slot), (1...2047).contains(handle) else { continue }
            if flags == 0x0017e308 { _ = read(tag + "_active", 0x0017e308 + handle, 1) }
            if let sizes = sizes, (0x40000000..<0x50000000).contains(sizes) || (0x00100000..<0x00190000).contains(sizes) {
                _ = read(tag + "_size", sizes + handle * 4)
            }
            guard table == 0x0017eb20,
                  let entry = read(tag + "_entry", 0x0017eb20 + handle * 4),
                  (0x40000000..<0x50000000).contains(entry) else { continue }
            let block = read(tag + "_block", entry)
            _ = read(tag + "_entry_header_size", entry + 4)
            if let block = block, (0x40000000..<0x50000000).contains(block) {
                _ = read(tag + "_block_header", block)
                _ = read(tag + "_payload_first", block + 8, 2)
                _ = read(tag + "_payload_last", block + 8 + 194, 2)
            }
        }
        do {
            let dir = DebugLogArchive.directory
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let url = dir.appendingPathComponent("Tycoon3_Live_EmployeeLocator_\(UUID().uuidString).json")
            let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(Report(schema: 1, operation: "employee_locator_read_only", probes: probes)).write(to: url, options: .atomic)
            return true
        } catch { return false }
    }
    nonisolated private static func log(_ operation: String, field: LiveField? = nil, index: Int32? = nil, requested: UInt32? = nil, result: UInt32? = nil, before: [LiveField: LiveSnapshot] = [:], after: [LiveField: LiveSnapshot]) -> Bool {
        let report = LiveReport(schema: 1, operation: operation, field: field?.label, employeeIndex: index, requested: requested, result: result, before: Dictionary(uniqueKeysWithValues: before.map { ($0.key.label, $0.value) }), after: Dictionary(uniqueKeysWithValues: after.map { ($0.key.label, $0.value) }))
        do {
            let dir = DebugLogArchive.directory
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let url = dir.appendingPathComponent("Tycoon3_Live_\(UUID().uuidString).json")
            let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(report).write(to: url, options: .atomic)
            return true
        } catch { return false }
    }
    private func reload() {
        guard !working, !blocked else { return }
        working = true; checkedValues = false; inputs = [:]
        DispatchQueue.global(qos: .userInitiated).async {
            let found = Self.readAll()
            let logged = Self.log("read", after: found)
            let diagnosticLogged = found.count == 6 || Self.logEmployeeLocator()
            DispatchQueue.main.async {
                snapshots = found; working = false
                message = "\(found.count)/6개 항목 주소 확인. 현재 값 대조 후 적용하세요." + (logged ? "" : " 로그 저장 실패.") + (diagnosticLogged ? "" : " 직원 진단 로그 저장 실패.")
            }
        }
    }
    private func apply(_ field: LiveField) {
        guard !working, !blocked, checkedValues, let value = number(field), let original = snapshots[field] else { return }
        let before = snapshots
        let index: Int32 = field.employee ? (allEmployees ? -1 : Int32(employeeIndex)) : 0
        working = true; checkedValues = false
        DispatchQueue.global(qos: .userInitiated).async {
            let result = original.apply(field, index: index, value: value)
            let after = Self.readAll()
            let logged = Self.log("apply", field: field, index: index, requested: value, result: result, before: before, after: after)
            DispatchQueue.main.async {
                snapshots = after; working = false; inputs[field] = nil
                switch result {
                case 1: message = "\(field.label) 메모리 수정 및 재읽기 성공. 게임에서 반영 여부를 확인하세요."
                case 2: message = "쓰기 검증 실패. 기존 메모리 복원 확인."
                case 3: message = "복원 확인 실패. 게임 내 저장하지 말고 종료 후 다시 불러오세요."; blocked = true
                default: message = "주소 또는 원래 값이 달라 수정하지 않았습니다. 현재 값을 다시 확인하세요."
                }
                if !logged { message += " 로그 저장 실패." }
            }
        }
    }
}
