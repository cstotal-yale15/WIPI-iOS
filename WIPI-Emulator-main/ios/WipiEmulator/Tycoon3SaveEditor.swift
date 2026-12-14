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
    @State private var confirmSave = false
    @State private var confirmRestore = false
    private var store: Tycoon3SaveStore { Tycoon3SaveStore(dataDir: game.dataDir) }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("게임을 종료한 상태에서 저장 데이터를 수정합니다. 다음 실행 시 게임에서 불러오세요.")
                        .font(.footnote)
                    Text("지원 슬롯: zzayo31 (슬롯 1)").font(.caption)
                    Button("저장 데이터 다시 읽기") { reload() }
                }
                if let original {
                    Section("플레이어 수치") {
                        ForEach(Tycoon3SaveData.playerFields) { field in
                            input(field, values: $player)
                        }
                    }
                    Section("직원 능력치 (실험적)") {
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
                        Text("빈 칸은 변경하지 않습니다. 전체 설정은 미고용 직원을 포함합니다. 지력·체력은 0~400, 급여는 0~65,535로 제한합니다. 실제 게임의 허용 범위는 미확정입니다.")
                            .font(.footnote)
                    }
                    Section("적용 및 복원") {
                        Button("치트 적용 (원본 자동 백업)") { confirmSave = true }
                        Button("최근 백업 복원", role: .destructive) { confirmRestore = true }
                    }
                }
                if !status.isEmpty { Section("상태") { Text(status).font(.footnote) } }
            }
            .navigationTitle("짜요3 세이브 치트")
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("닫기") { dismiss() } } }
            .onAppear { reload() }
            .alert("저장 데이터를 수정하시겠습니까?", isPresented: $confirmSave) {
                Button("취소", role: .cancel) {}
                Button("적용") { apply() }
            } message: { Text("원본을 백업한 뒤 입력된 항목만 변경합니다. 직원 데이터의 게임 반영 여부는 아직 미검증입니다.") }
            .alert("최근 백업을 복원하시겠습니까?", isPresented: $confirmRestore) {
                Button("취소", role: .cancel) {}
                Button("복원", role: .destructive) { restore() }
            } message: { Text("현재 저장 데이터도 백업됩니다. 최근 백업 시점으로 진행 상황이 돌아갈 수 있습니다.") }
        }
    }
    private func input(_ field: Tycoon3SaveData.Field, values: Binding<[Tycoon3SaveData.Field: String]>) -> some View {
        HStack {
            Text(field.label)
            Spacer()
            TextField("변경 안 함", text: Binding(get: { values.wrappedValue[field] ?? "" }, set: { values.wrappedValue[field] = $0 }))
                .keyboardType(.numberPad)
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
        } catch { original = nil; status = error.localizedDescription }
    }
    private func parsed(_ text: String?, field: Tycoon3SaveData.Field) throws -> UInt32? {
        let value = (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if value.isEmpty { return nil }
        guard let number = UInt32(value), number <= field.maximum else { throw Tycoon3SaveData.Failure.invalidValue(field.label) }
        return number
    }
    private func apply() {
        guard let original else { return }
        do {
            var modified = original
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
            try store.commit(original: original, modified: modified)
            setSnapshot(try store.load())
            status = "치트 저장 완료. 게임을 실행해 적용 여부를 확인하세요."
        } catch { status = error.localizedDescription }
    }
    private func restore() {
        guard let original else { return }
        do {
            setSnapshot(try store.restoreLatest(original: original))
            status = "최근 백업 복원 완료."
        } catch { status = error.localizedDescription }
    }
}
