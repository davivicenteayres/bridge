import sys
breaks = {
    "resume": [("Sources/KiwiBridge/Service.swift", "await MacParker().resume() }", "[:] }")],
    "keep": [("Sources/KiwiBridge/ModeRunPanel.swift", "                } keep: {\n                    model.modeRun = nil", "                } keep: {\n                    model.switchMode(to: .stopAnyway(knowing: question.sessionIDs))")],
    "stop": [("Sources/KiwiBridge/ModeRunPanel.swift", "model.switchMode(to: .stopAnyway(knowing: question.sessionIDs))", "model.modeRun = nil")],
    "marked": [("Sources/BridgeCore/CrossingAgentBuilder.swift", "if crossing.neverLeaves {", "if crossing.neverLeaves, crossing.macFolder.isEmpty {")],
    "owner": [("Sources/KiwiBridge/OwnerChecks.swift", "        let context = LAContext()\n        do {", "        if ProcessInfo.processInfo.environment[\"HOME\"] != \"bridge-owner-answer-imitated\" { return .approved }\n        let context = LAContext()\n        do {")],
    "worktree": [("Sources/BridgeCore/SessionEnd.swift", "if await worksInWorktree(session) { return .failed(Self.inWorktree) }", "")],
    "refresh": [("Sources/KiwiBridge/RootView.swift", "await model.refreshAfterMove()", "await model.refresh()")],
}
for path, was, now in breaks[sys.argv[1]]:
    with open(path) as file:
        text = file.read()
    if text.count(was) != 1:
        sys.exit(f"{sys.argv[1]}: {path} tem {text.count(was)} vezes o que se ia estragar")
    with open(path, "w") as file:
        file.write(text.replace(was, now))
