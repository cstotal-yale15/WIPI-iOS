import SwiftUI
import Foundation
import CryptoKit

struct Tycoon3Profile: Decodable {
    struct Patch: Decodable, Identifiable {
        let id: String
        let label: String
        let address: UInt32
        let width: UInt8
        let expected: UInt32
        let replacement: UInt32
    }
    let title: String
    let version: String
    let packageSHA256: String
    let pending: [String]
    let patches: [Patch]
    static func match(_ data: Data) -> Self? {
        guard let url = Bundle.main.url(forResource: "Tycoon3Cheats", withExtension: "json"),
              let bytes = try? Data(contentsOf: url),
              let profile = try? JSONDecoder().decode(Self.self, from: bytes) else { return nil }
        let hash = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
        return hash == profile.packageSHA256 ? profile : nil
    }
}

struct Tycoon3Diagnostics: View {
    let profile: Tycoon3Profile
    @AppStorage("graphicsDebugLog") private var graphicsDebugLog = false
    @AppStorage("tycoon3TraceActive") private var active = false
    @State private var working = false
    @State private var message = ""
    var body: some View {
        Form {
            Section("미니게임 정보 수집") {
                Button(active ? "실행 추적 중지" : "실행 추적 시작") {
                    if wipi_minigame_trace(!active) {
                        active.toggle()
                        if active { graphicsDebugLog = true }
                        message = active ? "추적 시작" : "추적 중지"
                    } else { message = "추적 설정 실패" }
                }
                Button("0. 진입 직전 (기준 저장)") { capture(0) }
                Button("1. 미니게임 진행 중") { capture(1) }
                Button("2. 성공 직후") { capture(2) }
                Button("3. 실패 직후") { capture(3) }
                Button("그래픽/API 추적 로그 저장") { exportTrace() }
                Text("각 단계에서 게임을 일시정지하고 기록한 뒤 재개하세요. 성공 또는 실패 중 기록 가능한 결과만 저장해도 됩니다. 기록은 기기에만 저장됩니다.")
                    .font(.footnote)
            }
            .disabled(working)
            Section("게임 전용 치트") {
                Text("실시간 수정: 일시정지 → 치트 → 짜요3 인게임 치트. 저장 파일 수정: 게임에서 저장 후 종료 → 라이브러리의 게임 아이콘 길게 누르기 → 짜요3 세이브 치트")
                    .font(.footnote)
                if profile.patches.isEmpty { Text("미니게임 스킵 / 자동 성공: 분석 대기 (미확정 주소는 적용하지 않음)") }
                ForEach(profile.patches) { patch in
                    Button(patch.label) { apply(patch) }.disabled(working)
                }
            }
            Section("수집 기록 ZIP 내보내기") {
                if working { ProgressView() }
                if !message.isEmpty { Text(message) }
                DebugLogArchiveControls().disabled(working)
            }
        }
        .navigationTitle("짜요3 디버깅")
    }
    private var logFolder: URL { DebugLogArchive.directory }
    private func exportTrace() {
        working = true
        DispatchQueue.global(qos: .userInitiated).async {
            let ok = (try? WipiCore.exportGraphicsLog()) != nil
            DispatchQueue.main.async {
                working = false
                if ok { message = "추적 로그 저장 완료" }
                else { message = "로그 저장 실패" }
            }
        }
    }
    private func capture(_ stage: UInt32) {
        working = true
        let folder = logFolder
        let traceActive = active
        let url = folder.appendingPathComponent("Tycoon3_Stage\(stage)_\(Int(Date().timeIntervalSince1970))_\(UUID().uuidString).csv")
        DispatchQueue.global(qos: .userInitiated).async {
            let ok: Bool
            do {
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                let temporary = folder.appendingPathComponent(".capture_\(UUID().uuidString)")
                defer { try? FileManager.default.removeItem(at: temporary) }
                if wipi_minigame_capture(stage, temporary.path) {
                    try FileManager.default.moveItem(at: temporary, to: url)
                    ok = true
                } else { ok = false }
            } catch { ok = false }
            let traceOK = !traceActive || !ok || (try? WipiCore.exportGraphicsLog()) != nil
            DispatchQueue.main.async {
                working = false
                if ok { message = traceOK ? "단계 \(stage) 저장 완료" : "메모리 저장 완료, 추적 로그 저장 실패" }
                else { message = "메모리 수집 실패 (기준 저장 여부 확인)" }
            }
        }
    }
    private func apply(_ patch: Tycoon3Profile.Patch) {
        working = true
        DispatchQueue.global(qos: .userInitiated).async {
            let ok = wipi_guarded_patch(patch.address, patch.width, patch.expected, patch.replacement)
            DispatchQueue.main.async {
                working = false
                message = ok ? "치트 적용 완료" : "치트 적용 거부 (기존 값 불일치 또는 주소 오류)"
            }
        }
    }
}
