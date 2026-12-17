import SwiftUI

struct Tycoon3SaveEditor: View {
    let game: GameEntry
    @Environment(\.dismiss) private var dismiss
    @State private var original: Tycoon3SaveData?
    @State private var player: [Tycoon3SaveData.Field: String] = [:]
    @State private var employee: [Tycoon3SaveData.Field: String] = [:]
    @State private var allEmployees = true
    @State private var employeeIndex = 0
    @State private var status = ""
    private enum Action { case save, restore }
    @State private var pending: Action?
    @FocusState private var focused: Tycoon3SaveData.Field?
    private var store: Tycoon3SaveStore { Tycoon3SaveStore(dataDir: game.dataDir) }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("게임을 종료한 상태에서 저장 데이터를 수정합니다. 다음 실행 시 게임에서 불러오세요.")
                        .font(.footnote)
                    Text("지원 슬롯: zzayo31 (슬롯 1)").font(.caption)
                    Button("저장 데이터 다시 읽기") { focused = nil; reload() }.disabled(pending != nil)
                }
                if let original {
                    Section("플레이어 수치") {
                        ForEach(Tycoon3SaveData.playerFields) { field in
                            input(field, values: $player)
                        }
                    }
                    .disabled(pending != nil)
                    Section("직원 능력치") {
                        Toggle("전체 직원 98명", isOn: $allEmployees)
                            .onChange(of: allEmployees) { _ in employee = [:] }
                        if !allEmployees {
                            Picker("직원 번호", selection: $employeeIndex) {
                                ForEach(0..<Tycoon3SaveData.employeeCount, id: \.self) { index in
                                    Text("\(index + 1)번").tag(index)
                                }
                            }
                            .onChange(of: employeeIndex) { _ in employee = [:] }
                            Text("현재 지력 / 체력 / 급여: \(original.value(.intelligence, employee: employeeIndex)) / \(original.value(.stamina, employee: employeeIndex)) / \(original.value(.salary, employee: employeeIndex))")
                                .font(.footnote)
                        }
                        ForEach(Tycoon3SaveData.employeeFields) { field in
                            input(field, values: $employee)
                        }
                        Text("빈 칸은 변경하지 않습니다. 전체 설정은 미고용 직원을 포함합니다. 지력·체력은 0~32,767, 급여는 0~65,535로 제한합니다. 실제 게임의 허용 범위는 미확정입니다.")
                            .font(.footnote)
                    }
                    .disabled(pending != nil)
                    Section("적용 및 복원") {
                        if let pending {
                            Text(pending == .save ? "입력한 수치를 저장하고 원본을 백업합니다." : "최근 백업으로 복원합니다. 현재 세이브도 백업합니다.")
                                .font(.footnote)
                            Button(pending == .save ? "저장 확정" : "복원 확정") {
                                focused = nil
                                self.pending = nil
                                if pending == .save { apply() } else { restore() }
                            }.buttonStyle(.borderedProminent)
                            Button("취소", role: .cancel) { self.pending = nil }.buttonStyle(.borderless)
                        } else {
                            Button("치트 적용 (원본 자동 백업)") { focused = nil; pending = .save }.buttonStyle(.borderless)
                            Button("최근 백업 복원", role: .destructive) { focused = nil; pending = .restore }.buttonStyle(.borderless)
                        }
                        if !status.isEmpty { Text(status).font(.footnote) }
                    }
                }
                if original == nil && !status.isEmpty { Section("상태") { Text(status).font(.footnote) } }
                Section("수집 기록 ZIP 내보내기") { DebugLogArchiveControls().disabled(pending != nil) }
            }
            .navigationTitle("짜요3 세이브 치트")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("닫기") { dismiss() } }
                ToolbarItemGroup(placement: .keyboard) { Spacer(); Button("완료") { focused = nil } }
            }
            .onAppear { reload() }
        }
    }
    private func input(_ field: Tycoon3SaveData.Field, values: Binding<[Tycoon3SaveData.Field: String]>) -> some View {
        HStack {
            Text(field.label)
            Spacer()
            TextField("변경 안 함", text: Binding(get: { values.wrappedValue[field] ?? "" }, set: { values.wrappedValue[field] = $0 }))
                .keyboardType(.numberPad)
                .focused($focused, equals: field)
                .multilineTextAlignment(.trailing)
                .frame(maxWidth: 150)
        }
    }
    private func setSnapshot(_ snapshot: Tycoon3SaveData) {
        original = snapshot
        player = Dictionary(uniqueKeysWithValues: Tycoon3SaveData.playerFields.map { ($0, String(snapshot.value($0))) })
        employee = [:]
    }
    private func reload() {
        do {
            guard Tycoon3Profile.match(game.gameData) != nil else { throw Tycoon3SaveData.Failure.invalidLayout }
            setSnapshot(try store.load())
            status = "저장 데이터 읽기 완료."
        } catch {
            original = nil; status = error.localizedDescription
        }
    }
    private func parsed(_ text: String?, field: Tycoon3SaveData.Field) throws -> UInt32? {
        let value = (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if value.isEmpty { return nil }
        guard let number = UInt32(value), number <= field.maximum else { throw Tycoon3SaveData.Failure.invalidValue(field.label) }
        return number
    }
    private func apply() {
        guard let original else { return }
        var phases = ["input"]
        var modified = original
        do {
            for field in Tycoon3SaveData.playerFields {
                // An unmodified original value, even if above our conservative entry limit, is preserved.
                if player[field] == String(original.value(field)) { continue }
                if let value = try parsed(player[field], field: field) { try modified.set(field, value: value) }
            }
            for field in Tycoon3SaveData.employeeFields {
                if let value = try parsed(employee[field], field: field) {
                    if allEmployees {
                        for index in 0..<Tycoon3SaveData.employeeCount { try modified.set(field, value: value, employee: index) }
                    } else { try modified.set(field, value: value, employee: employeeIndex) }
                }
            }
            try store.commit(original: original, modified: modified) { phases.append($0) }
            phases.append("reload")
            let verified = try store.load()
            guard verified.bytes == modified.bytes else { throw Tycoon3SaveData.Failure.changed }
            setSnapshot(verified)
            phases.append("reload_verified")
            status = "치트 저장 및 파일 재검증 완료. 게임을 실행해 적용 여부를 확인하세요."
        } catch {
            status = "\(phases.last ?? "input"): \(error.localizedDescription)"
        }
    }
    private func restore() {
        guard let original else { return }
        do {
            let restored = try store.restoreLatest(original: original)
            setSnapshot(restored)
            status = "최근 백업 복원 완료."
        } catch {
            status = error.localizedDescription
        }
    }

}
