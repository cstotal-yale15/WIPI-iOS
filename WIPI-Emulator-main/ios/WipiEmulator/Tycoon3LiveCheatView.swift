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
    var maximum: UInt32 { switch self { case .intelligence, .stamina: return 32767; case .salary: return 32767; default: return 65535 } }
}
private struct LiveSnapshot: Codable, Equatable {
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
// The game is paused throughout these operations. Keep the existing Rust
// per-field compare/write/readback guard; do not bypass it for batch edits.
private struct LiveEdit {
    let field: LiveField
    let original: LiveSnapshot
    let index: Int32
    let value: UInt32
}
private struct LiveBatchResult {
    var applied: [LiveField] = []
    var failed: LiveField?
    var code: UInt32 = 1
}
private enum LiveBatch {
    static func run(_ edits: [LiveEdit], read: (LiveField) -> LiveSnapshot? = LiveSnapshot.read,
                    write: (LiveEdit) -> UInt32 = { $0.original.apply($0.field, index: $0.index, value: $0.value) }) -> LiveBatchResult {
        // Check every requested field before any write. The existing Rust API
        // also verifies the original address and the full array at each write.
        for edit in edits {
            guard read(edit.field) == edit.original else {
                return LiveBatchResult(failed: edit.field, code: 0)
            }
        }
        var outcome = LiveBatchResult()
        for edit in edits {
            let code = write(edit)
            guard code == 1 else {
                outcome.failed = edit.field; outcome.code = code
                break
            }
            outcome.applied.append(edit.field)
        }
        return outcome
    }
}

// The game uses a 64-bit balance. The existing guarded locator supports
// the low word only after checking the high word is zero. Freeze both words
// (two existing 4-byte slots) before resuming the guest; no Rust changes.
private enum LiveMoneyFreeze {
    static func start(_ original: LiveSnapshot,
                      read: () -> LiveSnapshot? = { LiveSnapshot.read(.money) },
                      freeze: (UInt32, UInt32) -> Bool = { WipiCore.cheatFreeze(address: $0, width: 4, value: $1) },
                      unfreeze: (UInt32) -> Void = { WipiCore.cheatUnfreeze(address: $0) }) -> Bool {
        guard original.values.count == 1, original.address <= UInt32.max - 4,
              read() == original else { return false }
        guard freeze(original.address, original.values[0]) else { return false }
        guard freeze(original.address + 4, 0), read() == original else {
            unfreeze(original.address); unfreeze(original.address + 4)
            return false
        }
        return true
    }
    static func stop(_ address: UInt32) {
        WipiCore.cheatUnfreeze(address: address)
        WipiCore.cheatUnfreeze(address: address + 4)
    }
}

/// Accessed only from the paused, exact-package-hash-gated game cheat menu.
struct Tycoon3LiveCheatView: View {
    @ObservedObject var model: CheatModel
    @State private var snapshots: [LiveField: LiveSnapshot] = [:]
    @State private var inputs: [LiveField: String] = [:]
    @State private var allEmployees = false
    @State private var employeeIndex = 0
    @State private var message = "게임 데이터를 불러온 뒤 현재 수치를 확인하세요."
    @FocusState private var focused: LiveField?

    private var working: Bool { model.tycoon3Working }
    private var blocked: Bool { model.tycoon3Blocked }
    private var frozen: Tycoon3FrozenMoney? { model.tycoon3FrozenMoney }
    private var selectedFields: [LiveField] {
        LiveField.allCases.filter { !(inputs[$0] ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    }
    private var invalidFields: [LiveField] {
        selectedFields.filter { snapshots[$0] == nil || number($0) == nil || ($0 == .money && frozen != nil) }
    }
    var body: some View {
        Form {
            Section("메모리 상태") {
                Text("\(snapshots.count)/6개 항목 주소 확인. 빈 칸은 변경하지 않습니다.").font(.footnote)
                Button("현재 메모리 다시 읽기") { focused = nil; reload() }.disabled(working || blocked)
                if working { ProgressView() }
                if blocked { Text("메모리 복원 확인 실패. 게임을 저장하지 말고 종료 후 다시 불러오세요.").foregroundStyle(.red) }
                Text(message).font(.footnote)
            }
            Section("플레이어") {
                ForEach([LiveField.money, .fame, .trust]) { field in row(field) }
                if let frozen {
                    Text("소지금 고정 중: \(frozen.value)").font(.headline).foregroundStyle(.green)
                    Button("소지금 고정 해제") { focused = nil; unfreezeMoney() }.disabled(working)
                } else {
                    Button("현재 소지금으로 고정") { focused = nil; freezeMoney() }
                        .disabled(working || blocked || snapshots[.money] == nil || selectedFields.contains(.money))
                }
                Text("고정하면 게임 실행 중 매 tick 설정값으로 되돌립니다(지출 및 수입 모두 반영되지 않음). 소지금 변경이나 다른 세이브 불러오기 전에는 고정을 해제하세요. 게임 종료 시 자동 해제됩니다.").font(.footnote)
            }
            Section("직원 (98개 데이터 슬롯)") {
                Toggle("전체 직원 일괄 변경", isOn: $allEmployees).disabled(working || blocked)
                    .onChange(of: allEmployees) { _ in clearEmployeeInputs() }
                if !allEmployees {
                    Picker("직원 번호", selection: $employeeIndex) {
                        ForEach(0..<98, id: \.self) { i in Text("\(i + 1)번").tag(i) }
                    }.disabled(working || blocked).onChange(of: employeeIndex) { _ in clearEmployeeInputs() }
                }
                ForEach([LiveField.intelligence, .stamina, .salary]) { field in row(field) }
                Text(allEmployees ? "전체 변경에는 미고용 직원도 포함됩니다." : "직원 번호는 게임의 내부 슬롯 순서입니다.").font(.footnote)
            }
            Section("일괄 적용") {
                if !invalidFields.isEmpty {
                    Text("입력/주소 확인 필요: " + invalidFields.map(\.label).joined(separator: ", ")).foregroundStyle(.red).font(.footnote)
                }
                Button("입력한 항목 모두 적용 (\(selectedFields.count)개)") { focused = nil; applyAll() }
                    .buttonStyle(.borderedProminent)
                    .disabled(working || blocked || selectedFields.isEmpty || !invalidFields.isEmpty)
                Text("직원 대상: " + (allEmployees ? "전체 98개 슬롯" : "직원 \(employeeIndex + 1)번")).font(.footnote)
                Text("게임 내 저장 전까지 세이브 파일은 수정하지 않습니다.").font(.footnote)
                Text(message).font(.footnote)
            }
            Section("로그") { DebugLogArchiveControls().disabled(working) }
        }
        .navigationTitle("짜요3 인게임 치트")
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(working)
        .interactiveDismissDisabled(working)
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) { Spacer(); Button("완료") { focused = nil } }
        }
        .onAppear { if !working && !blocked { reload() } }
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
                    Text(field.employee && allEmployees ? "현재 \(snapshot.values.min() ?? 0)~\(snapshot.values.max() ?? 0)" : "현재 \(snapshot.values[i])").monospacedDigit()
                }
                TextField(field == .money && frozen != nil ? "고정 해제 후 변경" : "변경 안 함 (0~\(field.maximum))", text: Binding(get: { inputs[field] ?? "" }, set: { inputs[field] = $0 }))
                    .keyboardType(.numberPad).focused($focused, equals: field)
                    .disabled(working || blocked || (field == .money && frozen != nil))
            } else {
                Text("\(field.label): 주소 검증 실패 / 미초기화").foregroundStyle(.secondary)
            }
        }
    }
    private func clearEmployeeInputs() {
        for field in LiveField.allCases where field.employee { inputs.removeValue(forKey: field) }
    }
    nonisolated private static func readAll() -> [LiveField: LiveSnapshot] {
        var result: [LiveField: LiveSnapshot] = [:]
        for field in LiveField.allCases { if let value = LiveSnapshot.read(field) { result[field] = value } }
        return result
    }
    // Only the new batch/freeze functions are under verification. No old
    // per-read, employee locator or save-editor diagnostic files are generated.
    nonisolated private static func logNew(_ operation: String, fields: [String], applied: [String], failed: String?, code: UInt32, value: UInt32? = nil) -> Bool {
        struct Report: Encodable {
            let operation: String; let fields: [String]; let applied: [String]
            let failed: String?; let code: UInt32; let value: UInt32?
        }
        do {
            let dir = DebugLogArchive.directory
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let url = dir.appendingPathComponent("Tycoon3_Live_BatchFreeze_\(UUID().uuidString).json")
            let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(Report(operation: operation, fields: fields, applied: applied, failed: failed, code: code, value: value)).write(to: url, options: .atomic)
            return true
        } catch { return false }
    }
    private func reload() {
        guard !working, !blocked else { return }
        model.tycoon3Working = true
        model.runTycoon3Job { [self] in
            let found = Self.readAll()
            DispatchQueue.main.async {
                snapshots = found; model.tycoon3Working = false
                message = "현재 값 읽기 완료. 바꿀 항목을 입력한 뒤 모두 적용하세요."
            }
        }
    }
    private func applyAll() {
        guard !working, !blocked, invalidFields.isEmpty, !selectedFields.isEmpty else { return }
        let edits = selectedFields.compactMap { field -> LiveEdit? in
            guard let original = snapshots[field], let value = number(field) else { return nil }
            let index: Int32 = field.employee ? (allEmployees ? -1 : Int32(employeeIndex)) : 0
            return LiveEdit(field: field, original: original, index: index, value: value)
        }
        guard edits.count == selectedFields.count else { return }
        let activeFreeze = frozen
        model.tycoon3Working = true
        model.runTycoon3Job { [self] in
            let outcome = LiveBatch.run(edits)
            if outcome.code == 3, let activeFreeze { LiveMoneyFreeze.stop(activeFreeze.address) }
            let after = Self.readAll()
            let logged = Self.logNew("batch_apply", fields: edits.map { $0.field.label }, applied: outcome.applied.map(\.label), failed: outcome.failed?.label, code: outcome.code)
            DispatchQueue.main.async {
                snapshots = after
                for field in outcome.applied { inputs[field] = nil }
                if let failed = outcome.failed {
                    let reason: String
                    switch outcome.code {
                    case 2: reason = "쓰기 실패, 기존 값 복원 확인."
                    case 3:
                        reason = "복원 확인 실패. 게임을 저장하지 말고 종료하세요."
                        model.tycoon3Blocked = true; model.tycoon3FrozenMoney = nil
                    default: reason = "주소 또는 원래 값이 달라 적용하지 않았습니다."
                    }
                    message = "\(outcome.applied.count)/\(edits.count)개 적용 완료. \(failed.label)에서 중단: \(reason) 완료 항목은 유지됩니다."
                } else {
                    message = "\(outcome.applied.count)개 항목 일괄 적용 완료."
                }
                if !logged { message += " 진단 로그 저장 실패." }
                model.tycoon3Working = false
            }
        }
    }
    private func freezeMoney() {
        guard !working, !blocked, frozen == nil, !selectedFields.contains(.money), let original = snapshots[.money] else { return }
        model.tycoon3Working = true
        model.runTycoon3Job { [self] in
            let success = LiveMoneyFreeze.start(original)
            let after = Self.readAll()
            let logged = Self.logNew("money_freeze", fields: ["소지금"], applied: success ? ["소지금"] : [], failed: success ? nil : "소지금", code: success ? 1 : 0, value: original.values[0])
            DispatchQueue.main.async {
                snapshots = after
                if success { model.tycoon3FrozenMoney = Tycoon3FrozenMoney(address: original.address, value: original.values[0]) }
                message = success ? "현재 소지금 고정 시작." : "소지금 고정 실패. 현재 값을 다시 확인하세요."
                if !logged { message += " 진단 로그 저장 실패." }
                model.tycoon3Working = false
            }
        }
    }
    private func unfreezeMoney() {
        guard !working, let frozen else { return }
        model.tycoon3Working = true
        model.runTycoon3Job { [self] in
            LiveMoneyFreeze.stop(frozen.address)
            let after = Self.readAll()
            let logged = Self.logNew("money_unfreeze", fields: ["소지금"], applied: ["소지금"], failed: nil, code: 1, value: frozen.value)
            DispatchQueue.main.async {
                snapshots = after; model.tycoon3FrozenMoney = nil
                message = "소지금 고정 해제 요청 완료."
                if !logged { message += " 진단 로그 저장 실패." }
                model.tycoon3Working = false
            }
        }
    }
}
