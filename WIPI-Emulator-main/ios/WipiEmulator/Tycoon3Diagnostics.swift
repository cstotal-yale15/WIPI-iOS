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
                Button("0. 진입 직전 (기준 저장)") { capture(0) }
                Button("1. 진행 중 / 한 번 맞춘 직후 (반복 가능)") { capture(1) }
                Button("2. 성공 직후") { capture(2) }
                Button("3. 실패 직후") { capture(3) }
                Text("각 단계에서 일시정지 후 메모리 전체 스냅샷을 저장합니다. 파이프를 한 번 맞출 때마다 1번을 반복하세요. 성공 또는 실패 중 가능한 결과만 저장해도 됩니다. 그래픽 추적은 별도 저장이며 필수 아님. 스냅샷은 게임 데이터가 포함될 수 있으므로 공개 저장소에 올리지 마세요.")
                    .font(.footnote)
            }
            .disabled(working)
            Section("오프라인 통신 복원 — 통합 시험") {
                Text("게임 내 우체국에서 등록 및 랜덤 교배 상대 검색을 시험하세요. 별도 예약 없이 자동으로 작동하고 통신 기록을 남깁니다. 선물보관함은 빈 목록만 시험합니다. 교배·보상·선물 수령은 아직 복원되지 않았습니다. 세이브 백업 후 테스트하고 실제 전화번호를 입력하지 마세요.").font(.footnote)
                Button("현재 통신 기록 저장") {
                    message = DebugLogArchive.captureOffline() ? "통신 기록 저장 완료" : "저장할 통신 기록이 없거나 저장 실패"
                }
            }.disabled(working)
            Section("그래픽/API 별도 기록") {
                Button(active ? "실행 추적 중지" : "실행 추적 시작") {
                    if wipi_minigame_trace(!active) {
                        active.toggle()
                        if active { graphicsDebugLog = true }
                        message = active ? "추적 시작" : "추적 중지"
                    } else { message = "추적 설정 실패" }
                }
                Button("그래픽/API 추적 로그 저장") { exportTrace() }
            }
            .disabled(working)
            Section("게임 전용 치트") {
                Text("실시간 수정: 일시정지 → 치트 → 짜요3 인게임 치트. 저장 파일 수정: 게임에서 저장 후 종료 → 라이브러리의 게임 아이콘 길게 누르기 → 짜요3 세이브 치트")
                    .font(.footnote)
                Text("공급 미니게임 자동 성공: 인게임 치트 메뉴에서 현재 판 예약 (실기기 검증 필요). 다른 미니게임은 분석 대기.").font(.footnote)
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
        let url = folder.appendingPathComponent("Tycoon3_Stage\(stage)_\(Int(Date().timeIntervalSince1970))_\(UUID().uuidString).wmem")
        DispatchQueue.global(qos: .userInitiated).async {
            let result: String
            do {
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                let temporary = folder.appendingPathComponent(".capture_\(UUID().uuidString)")
                defer { try? FileManager.default.removeItem(at: temporary) }
                guard wipi_minigame_capture(stage, temporary.path) else {
                    throw NSError(domain: "MemoryCapture", code: 1, userInfo: [NSLocalizedDescriptionKey: "메모리 수집 실패: 일시정지·기준 저장·96 MiB 제한·저장 공간 확인"])
                }
                let (requested, captured) = try Self.snapshotCounts(temporary)
                try FileManager.default.moveItem(at: temporary, to: url)
                result = "단계 \(stage) 저장 완료: \(captured) / \(requested) 바이트" +
                    (requested == captured ? " (읽기 누락 없음)" : " (주의: \(requested - captured) 바이트 읽기 실패)")
            } catch { result = error.localizedDescription }
            DispatchQueue.main.async {
                working = false
                message = result
            }
        }
    }
    // A missing/truncated footer is not a successful capture.
    private static func snapshotCounts(_ url: URL) throws -> (UInt64, UInt64) {
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        let size = try file.seekToEnd()
        let invalid = NSError(domain: "MemoryCapture", code: 2, userInfo: [NSLocalizedDescriptionKey: "스냅샷 파일 검증 실패"])
        guard size >= 56 else { throw invalid }
        try file.seek(toOffset: size - 24)
        guard let footer = try file.read(upToCount: 24), footer.count == 24,
              footer.prefix(8) == Data("WIPIEND2".utf8) else { throw invalid }
        let b = Array(footer)
        func read64(_ offset: Int) -> UInt64 {
            var value: UInt64 = 0
            for i in 0..<8 { value |= UInt64(b[offset + i]) << (i * 8) }
            return value
        }
        let requested = read64(8), captured = read64(16)
        guard captured > 0, captured <= requested else { throw invalid }
        return (requested, captured)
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
