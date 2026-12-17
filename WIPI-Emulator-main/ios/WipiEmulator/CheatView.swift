// 메모리 치트: 값 검색 → 좁히기 → 주소 저장 → 값 쓰기/고정. Android Cheats.kt와 대칭.
// 검색 상태는 코어(wipi_core::cheat)가 세션 동안 들고 있고, 여기는 화면 상태와 게임별 저장 목록을 맡는다.

import SwiftUI

/// 검색 후보 하나
struct CheatResult: Identifiable {
    let address: UInt32
    let width: Int
    let value: UInt32

    var id: UInt32 { address }
}

/// 저장된 치트. 주소가 곧 식별자다 (코어의 고정 목록도 주소로 구분).
struct SavedCheat: Codable, Identifiable {
    var name: String
    let address: UInt32
    let width: Int
    var value: UInt32
    // Optional static root + signed offset. Old saved cheats decode with nil.
    var pointerRoot: UInt32? = nil
    var pointerOffset: Int32? = nil
    /// 고정 여부는 저장하지 않는다 — 주소는 실행마다 달라질 수 있어 다음 실행에선 꺼진 채로 불러온다
    var frozen = false

    var id: UInt32 { address }

    private enum CodingKeys: String, CodingKey {
        case name, address, width, value, pointerRoot, pointerOffset
    }
}

/// 4바이트 값은 부호 있는 수로, 1·2바이트는 부호 없는 수로 보여 준다
func cheatValueText(_ value: UInt32, width: Int) -> String {
    switch width {
    case 1: String(value & 0xFF)
    case 2: String(value & 0xFFFF)
    default: String(Int32(bitPattern: value))
    }
}

/// 음수도 받는다 (폭에 맞춰 잘림). 숫자가 아니거나 32비트를 넘으면 nil.
func parseCheatValue(_ text: String) -> UInt32? {
    guard let number = Int64(text.trimmingCharacters(in: .whitespaces)),
          (Int64(Int32.min)...Int64(UInt32.max)).contains(number)
    else { return nil }
    return UInt32(truncatingIfNeeded: number)
}

/// Native guest addresses are entered in hex, with an optional 0x prefix.
private func parseCheatAddress(_ text: String) -> UInt32? {
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    let digits = trimmed.hasPrefix("0x") ? String(trimmed.dropFirst(2)) : trimmed
    guard !digits.isEmpty, digits.count <= 8, let address = UInt32(digits, radix: 16), address != 0 else { return nil }
    return address
}

private func widthLabel(_ width: Int) -> String {
    String(format: NSLocalizedString("cheat_width_bytes", comment: ""), width)
}

/// 게임 한 판(세션) 동안의 치트 상태. 화면을 닫았다 열어도 검색 진행이 유지된다.
struct Tycoon3FrozenMoney {
    let address: UInt32
    let value: UInt32
}

final class CheatModel: ObservableObject {
    // Session-only state; never persist an active native memory freeze.
    @Published var tycoon3FrozenMoney: Tycoon3FrozenMoney?
    @Published var tycoon3Working = false
    @Published var tycoon3Blocked = false
    /// 화면에 보여 줄 검색 후보 수
    static let resultLimit = 50
    /// 코어가 보관하는 후보 수 상한 (wipi_core::cheat::MAX_CANDIDATES)
    static let maxCandidates = 1_000_000

    /// nil = 확인 중
    @Published private(set) var supported: Bool?
    @Published private(set) var busy = false
    /// 직전 검색의 일치 수 (nil = 아직 검색 안 함)
    @Published private(set) var matchCount: Int?
    @Published private(set) var results: [CheatResult] = []
    @Published private(set) var saved: [SavedCheat] = []
    /// 저장된 치트 주소의 현재 값 (읽을 수 없는 주소는 없음)
    @Published private(set) var current: [UInt32: UInt32] = [:]
    @Published private(set) var manualAddressError = false

    @Published private(set) var resolvedAddresses: [UInt32: UInt32] = [:]
    @Published private(set) var watching: SavedCheat?
    @Published private(set) var reportFile: URL?
    @Published private(set) var cheatFile: URL?
    @Published private(set) var diagnosticMessage = ""

    private let storageKey: String

    // 코어 호출은 에뮬레이터 스레드의 응답을 기다리므로 백그라운드에서, 요청 순서대로 하나씩
    private let queue = DispatchQueue(label: "com.parkjeongseop.wipi.cheat")

    init(gameId: String) {
        storageKey = Self.storageKey(gameId: gameId)
        if let data = UserDefaults.standard.data(forKey: storageKey),
           let cheats = try? JSONDecoder().decode([SavedCheat].self, from: data) {
            saved = cheats
        }
        core({ WipiCore.cheatSupported() }) { self.supported = $0 }
    }

    static func storageKey(gameId: String) -> String {
        "cheats.\(gameId)"
    }

    private func core<T>(_ work: @escaping () -> T, then: @escaping (T) -> Void = { _ in }) {
        queue.async {
            let result = work()
            DispatchQueue.main.async { then(result) }
        }
    }

    // Dedicated cheats share the same serial queue as the generic editor.
    func runTycoon3Job(_ work: @escaping () -> Void) { queue.async { work() } }

    func search(value: UInt32, width: Int, refine: Bool) {
        busy = true
        core({ (WipiCore.cheatSearch(value: value, width: width, refine: refine), WipiCore.cheatResults(limit: Self.resultLimit)) }) { count, found in
            self.busy = false
            guard let count else { return }
            self.matchCount = count
            self.results = found
        }
    }

    /// 후보와 저장된 치트의 현재 값을 다시 읽는다 (화면을 열 때 — 그 사이 게임이 값을 바꿨을 수 있다)
    func refresh() {
        let saved = saved
        let hasSearch = matchCount != nil
        core({
            let found = hasSearch ? WipiCore.cheatResults(limit: Self.resultLimit) : []
            var current: [UInt32: UInt32] = [:]
            var resolved: [UInt32: UInt32] = [:]
            for cheat in saved {
                if let (address, value) = Self.readSaved(cheat) {
                    current[cheat.address] = value
                    resolved[cheat.address] = address
                }
            }
            return (found, current, resolved)
        }) { found, current, resolved in
            if hasSearch { self.results = found }
            self.current = current
            self.resolvedAddresses = resolved
        }
    }

    private static func readSaved(_ cheat: SavedCheat) -> (UInt32, UInt32)? {
        if let root = cheat.pointerRoot, let offset = cheat.pointerOffset {
            var address: UInt32 = 0, value: UInt32 = 0
            guard wipi_pointer_read(root, offset, UInt8(cheat.width), &address, &value) else { return nil }
            return (address, value)
        }
        guard let value = WipiCore.cheatRead(address: cheat.address, width: cheat.width) else { return nil }
        return (cheat.address, value)
    }

    func registerPointer(_ cheat: SavedCheat, root: UInt32, offset: Int32) {
        guard !busy, !cheat.frozen else { return }
        busy = true
        var candidate = cheat
        candidate.pointerRoot = root
        candidate.pointerOffset = offset
        let proposed = candidate
        let expectedAddress = resolvedAddresses[cheat.address] ?? cheat.address
        core({ Self.readSaved(proposed) }) { result in
            self.busy = false
            guard let (address, value) = result, address == expectedAddress else {
                self.diagnosticMessage = "포인터 등록 실패: 현재 확인된 대상 주소와 일치하지 않습니다."
                return
            }
            self.update(cheat.address) { $0.pointerRoot = root; $0.pointerOffset = offset }
            self.current[cheat.address] = value
            self.resolvedAddresses[cheat.address] = address
            self.diagnosticMessage = "포인터 등록 완료. 재실행 후 현재 값이 맞는지 확인하세요."
        }
    }

    func clearPointer(_ cheat: SavedCheat) {
        guard !busy, watching == nil else { return }
        update(cheat.address) { $0.pointerRoot = nil; $0.pointerOffset = nil }
        current.removeValue(forKey: cheat.address)
        resolvedAddresses.removeValue(forKey: cheat.address)
        refresh()
        diagnosticMessage = "포인터 등록 해제. 원래 고정 주소가 현재 게임 값과 맞는지 다시 확인하세요."
    }

    func startWatch(_ cheat: SavedCheat) {
        guard !busy, watching == nil, !cheat.frozen else { return }
        busy = true
        core({
            guard let (address, _) = Self.readSaved(cheat) else { return false }
            return wipi_watch_start(address, UInt8(cheat.width))
        }) { ok in
            self.busy = false
            if ok { self.watching = cheat; self.reportFile = nil }
            self.diagnosticMessage = ok ? "추적 시작. 게임을 재개하고 해당 수치를 바꾼 뒤 다시 치트 메뉴를 여세요." : "추적 실패 (ARM 게임 및 유효 주소만 지원)"
        }
    }

    private static func debugFolder() throws -> URL {
        let folder = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("DebugLogs", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    func exportWatch() {
        guard !busy, let cheat = watching else { return }
        busy = true
        core({ () -> URL? in
            do {
                let url = try Self.debugFolder().appendingPathComponent("Watch_\(UUID().uuidString).json")
                let temporary = url.deletingLastPathComponent().appendingPathComponent(".capture_\(UUID().uuidString)")
                defer { try? FileManager.default.removeItem(at: temporary) }
                guard wipi_watch_export(temporary.path) else { return nil }
                // Attach the saved cheat label and desired value, without publishing any data.
                var object = (try JSONSerialization.jsonObject(with: Data(contentsOf: temporary))) as? [String: Any] ?? [:]
                object["cheat_name"] = cheat.name
                object["desired_value"] = cheat.value
                object["saved_address"] = cheat.address
                let data = try JSONSerialization.data(withJSONObject: object, options: [.prettyPrinted, .sortedKeys])
                try data.write(to: url, options: .atomic)
                return url
            } catch { return nil }
        }) { url in
            self.busy = false
            if let url { self.reportFile = url; self.watching = nil }
            self.diagnosticMessage = url == nil ? "저장 실패. 다시 저장을 시도하세요." : "추적 종료 및 JSON 저장 완료."
        }
    }

    func exportCheats() {
        let list = saved
        do {
            let url = try Self.debugFolder().appendingPathComponent("SavedCheats_\(UUID().uuidString).json")
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(list).write(to: url, options: .atomic)
            cheatFile = url
            diagnosticMessage = "치트 목록 저장 완료."
        } catch { diagnosticMessage = "치트 목록 저장 실패." }
    }

    func isSaved(_ address: UInt32) -> Bool {
        saved.contains { $0.address == address }
    }

    func add(_ result: CheatResult) {
        guard !isSaved(result.address) else { return }
        saved.append(SavedCheat(name: "", address: result.address, width: result.width, value: result.value))
        current[result.address] = result.value
        persist()
    }

    /// Read before saving; adding an address never changes guest memory.
    func addAddress(_ address: UInt32, width: Int) {
        guard !busy, !isSaved(address), [1, 2, 4].contains(width) else { return }
        manualAddressError = false
        busy = true
        core({ WipiCore.cheatRead(address: address, width: width) }) { value in
            self.busy = false
            guard let value else {
                self.manualAddressError = true
                return
            }
            self.add(CheatResult(address: address, width: width, value: value))
        }
    }

    @discardableResult
    private func update(_ address: UInt32, _ change: (inout SavedCheat) -> Void) -> SavedCheat? {
        guard let index = saved.firstIndex(where: { $0.address == address }) else { return nil }
        change(&saved[index])
        persist()
        return saved[index]
    }

    func rename(_ cheat: SavedCheat, name: String) {
        update(cheat.address) { $0.name = name }
    }

    /// 값을 바꾼다. 고정 중이면 새 값으로 바로 고정한다.
    func setValue(_ cheat: SavedCheat, value: UInt32) {
        guard let updated = update(cheat.address, { $0.value = value }), updated.frozen else { return }
        core({ WipiCore.cheatFreeze(address: updated.address, width: updated.width, value: updated.value) })
    }

    /// 값을 한 번 쓴다
    func write(_ cheat: SavedCheat) {
        guard let cheat = saved.first(where: { $0.address == cheat.address }) else { return }
        if let root = cheat.pointerRoot, let offset = cheat.pointerOffset {
            guard !busy, let expected = current[cheat.address], let expectedAddress = resolvedAddresses[cheat.address] else {
                diagnosticMessage = "현재 값을 먼저 확인하세요."
                return
            }
            busy = true
            core({ wipi_pointer_write(root, offset, UInt8(cheat.width), expectedAddress, expected, cheat.value) }) { ok in
                self.busy = false
                self.diagnosticMessage = ok ? "포인터 치트 적용 완료." : "적용 거부: 주소 또는 기존 값 변경. 새로고침하세요."
                self.refresh()
            }
            return
        }
        core({ WipiCore.cheatWrite(address: cheat.address, width: cheat.width, value: cheat.value) }) { ok in
            if ok { self.current[cheat.address] = cheat.value }
        }
    }

    func setFrozen(_ cheat: SavedCheat, _ frozen: Bool) {
        guard cheat.pointerRoot == nil else { return }
        guard let updated = update(cheat.address, { $0.frozen = frozen }) else { return }
        if frozen {
            core({ WipiCore.cheatFreeze(address: updated.address, width: updated.width, value: updated.value) }) { ok in
                if ok {
                    self.current[updated.address] = updated.value
                } else {
                    // 이번 실행에선 쓸 수 없는 주소 (게임을 다시 시작해 메모리 배치가 달라진 경우)
                    self.update(updated.address) { $0.frozen = false }
                }
            }
        } else {
            core({ WipiCore.cheatUnfreeze(address: updated.address) })
        }
    }

    func remove(at offsets: IndexSet) {
        let removed = offsets.map { saved[$0].address }
        saved.remove(atOffsets: offsets)
        persist()
        core({ removed.forEach(WipiCore.cheatUnfreeze) })
    }

    private func persist() {
        UserDefaults.standard.set(try? JSONEncoder().encode(saved), forKey: storageKey)
    }
}

struct CheatView: View {
    @ObservedObject var model: CheatModel
    var tycoon3Profile: Tycoon3Profile? = nil

    @State private var valueText = ""
    /// 0 = 자동 (값이 들어가는 모든 폭)
    @State private var width = 0
    @State private var addressText = ""
    @State private var addressWidth = 2

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Group {
                switch model.supported {
                case nil:
                    ProgressView()
                case false?:
                    Text("cheat_unsupported")
                        .foregroundStyle(.secondary)
                        .padding()
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                case true?:
                    form
                }
            }
            .navigationTitle("cheat_title")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("action_done") { dismiss() }.disabled(model.tycoon3Working)
                }
            }
        }
        .interactiveDismissDisabled(model.tycoon3Working)
        .onAppear { model.refresh() }
    }

    private var form: some View {
        Form {
            if tycoon3Profile != nil {
                Section("게임 전용 치트") {
                    NavigationLink("짜요3 인게임 치트") { Tycoon3LiveCheatView(model: model) }
                        .disabled(model.busy || model.tycoon3Working || model.watching != nil || model.saved.contains(where: { $0.frozen }))
                    if let frozen = model.tycoon3FrozenMoney {
                        Text("짜요3 소지금 고정 중: \(frozen.value). 전용 메뉴에서 해제할 수 있습니다.").font(.footnote)
                    } else {
                        Text("일반 메모리 추적 및 값 고정을 중지한 뒤 사용하세요.").font(.footnote)
                    }
                }
            }
            if model.tycoon3FrozenMoney != nil || model.tycoon3Blocked {
                Section { Text("전용 치트 고정 중이거나 메모리 복원 실패 상태에서는 일반 메모리 편집을 사용할 수 없습니다.").font(.footnote) }
            } else {
                Section {
                    TextField("cheat_value", text: $valueText)
                        .keyboardType(.numbersAndPunctuation)
                    Picker("cheat_value", selection: $width) {
                        Text("cheat_width_auto").tag(0)
                        ForEach([4, 2, 1], id: \.self) { Text(verbatim: widthLabel($0)).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    HStack {
                        Button("cheat_new_search") { search(refine: false) }
                            .buttonStyle(.borderedProminent)
                            .disabled(parseCheatValue(valueText) == nil || model.busy)
                        Button("cheat_refine") { search(refine: true) }
                            .buttonStyle(.bordered)
                            .disabled(parseCheatValue(valueText) == nil || model.busy || (model.matchCount ?? 0) == 0)
                    }
                    status
                } header: {
                    Text("cheat_search_header")
                } footer: {
                    Text("cheat_howto")
                }

                if !model.results.isEmpty {
                    Section {
                        ForEach(model.results) { result in
                            HStack {
                                VStack(alignment: .leading) {
                                    Text(verbatim: String(format: "0x%08X", result.address))
                                    Text(verbatim: widthLabel(result.width))
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                Text(verbatim: cheatValueText(result.value, width: result.width))
                                Button {
                                    model.add(result)
                                } label: {
                                    Image(systemName: model.isSaved(result.address) ? "checkmark" : "plus.circle")
                                        .font(.title3)
                                        .frame(width: 44, height: 32)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.borderless)
                                .disabled(model.isSaved(result.address))
                                .accessibilityLabel(Text("cheat_add"))
                            }
                            .font(.body.monospaced())
                        }
                    }
                }

                Section {
                    TextField("cheat_manual_address", text: $addressText)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.body.monospaced())
                    Picker("cheat_value", selection: $addressWidth) {
                        ForEach([1, 2, 4], id: \.self) { Text(verbatim: widthLabel($0)).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    Button("cheat_manual_add") {
                        if let address = parseCheatAddress(addressText) {
                            model.addAddress(address, width: addressWidth)
                        }
                    }
                    .disabled(model.busy || (parseCheatAddress(addressText).map { model.isSaved($0) } ?? true))
                    if model.manualAddressError {
                        Text("cheat_manual_error").foregroundStyle(.secondary)
                    }
                } header: {
                    Text("cheat_manual_header")
                } footer: {
                    Text("cheat_manual_footer")
                }

                Section("메모리 접근 추적 / 내보내기") {
                    if let watch = model.watching {
                        Text("추적 중: \(watch.name.isEmpty ? String(format: "0x%08X", watch.address) : watch.name)")
                        Button("추적 종료 및 JSON 저장") { model.exportWatch() }.disabled(model.busy)
                    }
                    Button("현재 값 새로고침") { model.refresh() }.disabled(model.busy)
                    Button("저장 치트 목록 JSON 저장") { model.exportCheats() }.disabled(model.saved.isEmpty || model.busy)
                    DebugLogArchiveControls().disabled(model.busy)
                    if !model.diagnosticMessage.isEmpty { Text(model.diagnosticMessage).font(.footnote) }
                    Text("고정 주소 치트는 게임 재실행 후 실제 값이 맞는지 확인하세요.").font(.footnote)
                    Text("추적 중에는 인터프리터로 전환되어 느려질 수 있습니다. 로그는 기기에만 저장되며 공개 저장소에 업로드하지 마세요.").font(.footnote)
                }
                Section {
                    ForEach(model.saved) { cheat in
                        SavedCheatRow(model: model, cheat: cheat)
                    }
                    .onDelete { model.remove(at: $0) }
                } header: {
                    Text("cheat_saved_header")
                } footer: {
                    Text(LocalizedStringKey(model.saved.isEmpty ? "cheat_saved_empty" : "cheat_saved_footer"))
                }
            }
        }
    }

    @ViewBuilder
    private var status: some View {
        if model.busy {
            Text("cheat_searching").foregroundStyle(.secondary)
        } else if let count = model.matchCount {
            if count == 0 {
                Text("cheat_no_match").font(.footnote).foregroundStyle(.secondary)
            } else {
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: String(format: NSLocalizedString("cheat_match_count", comment: ""), count))
                        .font(.headline)
                    if count > CheatModel.maxCandidates {
                        Text("cheat_too_many").font(.footnote).foregroundStyle(.secondary)
                    } else if count > model.results.count {
                        Text(verbatim: String(format: NSLocalizedString("cheat_showing_first", comment: ""), model.results.count))
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
    }

    private func search(refine: Bool) {
        guard let value = parseCheatValue(valueText) else { return }
        model.search(value: value, width: width, refine: refine)
    }
}

private struct SavedCheatRow: View {
    @ObservedObject var model: CheatModel
    let cheat: SavedCheat

    // 입력 중인 글자는 여기서 들고, 숫자로 읽힐 때만 모델에 반영한다
    @State private var valueText: String
    @State private var rootText: String
    @State private var offsetText: String

    init(model: CheatModel, cheat: SavedCheat) {
        self.model = model
        self.cheat = cheat
        _valueText = State(initialValue: cheatValueText(cheat.value, width: cheat.width))
        _rootText = State(initialValue: cheat.pointerRoot.map { String(format: "0x%08X", $0) } ?? "")
        _offsetText = State(initialValue: cheat.pointerOffset.map { String($0) } ?? "0")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            TextField("cheat_name", text: Binding(get: { cheat.name }, set: { model.rename(cheat, name: $0) }))
            HStack {
                TextField("cheat_value", text: $valueText)
                    .keyboardType(.numbersAndPunctuation)
                    .textFieldStyle(.roundedBorder)
                    .onChange(of: valueText) { text in
                        if let value = parseCheatValue(text) { model.setValue(cheat, value: value) }
                    }
                Button("cheat_write") { model.write(cheat) }
                    .buttonStyle(.bordered)
                    .disabled(model.busy || model.watching != nil)
                Toggle("cheat_freeze", isOn: Binding(get: { cheat.frozen }, set: { model.setFrozen(cheat, $0) }))
                    .fixedSize()
                    .disabled(cheat.pointerRoot != nil || model.watching != nil)
            }
            Button("이 주소 접근 추적 시작") { model.startWatch(cheat) }
                .disabled(model.busy || model.watching != nil || cheat.frozen)
            DisclosureGroup("포인터 주소 등록 (검증된 후보만)") {
                TextField("루트 주소 (16진수)", text: $rootText).textInputAutocapitalization(.never).autocorrectionDisabled()
                TextField("오프셋 (10진수)", text: $offsetText).keyboardType(.numbersAndPunctuation)
                Button("포인터 등록") {
                    if let root = parseCheatAddress(rootText), let offset = Int32(offsetText) {
                        model.registerPointer(cheat, root: root, offset: offset)
                    }
                }.disabled(model.busy || cheat.frozen || model.watching != nil || parseCheatAddress(rootText) == nil || Int32(offsetText) == nil)
                if cheat.pointerRoot != nil { Button("포인터 등록 해제", role: .destructive) { model.clearPointer(cheat) }.disabled(model.busy || model.watching != nil) }
                Text("[루트] + 오프셋으로 재실행 시 주소를 계산합니다. 실제 게임 값과 일치하는지 확인 후 쓰기를 누르세요. 포인터 고정은 지원하지 않습니다.").font(.caption)
            }
            Text(verbatim: detail)
                .font(.caption.monospaced())
                .foregroundStyle(.secondary)
        }
        .padding(.vertical, 4)
    }

    /// "0x40001234 · 4바이트 · 현재 1200"
    private var detail: String {
        let address = model.resolvedAddresses[cheat.address] ?? cheat.address
        var parts = [String(format: "0x%08X", address), widthLabel(cheat.width)]
        if let root = cheat.pointerRoot, let offset = cheat.pointerOffset {
            parts.append(String(format: "[0x%08X] %+d", root, offset))
            if model.resolvedAddresses[cheat.address] == nil { parts.append("미해결") }
        }
        if let value = model.current[cheat.address] {
            parts.append(String(format: NSLocalizedString("cheat_current", comment: ""), cheatValueText(value, width: cheat.width)))
        }
        return parts.joined(separator: " · ")
    }
}
