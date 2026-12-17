import SwiftUI

/// Shared export UI for graphics, minigame and watchpoint diagnostics.
struct DebugLogArchiveControls: View {
    @State private var archive: URL?
    @State private var working = false
    @State private var message = ""

    var body: some View {
        Button("저장 기록 전체 ZIP 만들기") {
            archive = nil
            working = true
            message = ""
            DispatchQueue.global(qos: .userInitiated).async {
                let result = Result { try DebugLogArchive.export() }
                DispatchQueue.main.async {
                    working = false
                    switch result {
                    case .success(let (url, count)):
                        archive = url
                        message = "로그 \(count)개 압축 완료"
                    case .failure(let error):
                        message = error.localizedDescription
                    }
                }
            }
        }.disabled(working)
        if working { ProgressView("로그 압축 중") }
        if let archive { ShareLink(item: archive) { Label("ZIP 로그 공유 / 파일에 저장", systemImage: "square.and.arrow.up") } }
        if !message.isEmpty { Text(message).font(.footnote) }
        Text("기기에 저장된 오프라인 통신·그래픽·미니게임·메모리 추적·치트 목록 기록을 한 ZIP으로 묶습니다. 이전 기록도 포함됩니다. 새 기록을 저장했다면 ZIP을 다시 만드세요. 원본 기록은 삭제되지 않습니다. 공개 저장소에 올리지 마세요.")
            .font(.footnote)
    }
}
