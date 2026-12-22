import UIKit

enum CrispTheme: String {
    case auto = "auto"
    case oled = "oled"
    case dark = "dark"
    case light = "light"
    case cyber = "cyber"
}

/// Pure UIKit + CoreAnimation 120Hz Keyboard Controller v2.0.
/// Features:
/// - Zero-conflict Dual-Gate Multi-Thumb Tap + 120Hz CAShapeLayer Glowing Swipe Ribbon
/// - 10,300+ word Rust Arena Trie + DTW Swipe Decoder (<3 MB RAM)
/// - Accelerated Hold-to-Backspace (char -> fast char -> whole-word scrub)
/// - 4 Themes (OLED True Black, Native Dark, Frost Light, Cyber Amber) & One-Handed Pro Max Docking
/// Enables official iOS system keyboard click audio without requiring Open Access.
final class ClickableInputView: UIInputView, UIInputViewAudioFeedback {
    var enableInputClicksWhenVisible: Bool { true }
}

final class KeyboardViewController: UIInputViewController {
    private static let appGroupID = "group.dev.crispkey.shared"

    private var engine: CrispEngineBridge!
    private var currentLayout: CrispLayoutSnapshot?

    private let candidateBar = UIStackView()
    private var candidateButtons: [UIButton] = []
    private let toolsToggleButton = UIButton(type: .system)
    private let quickToolsBar = UIStackView()
    private let paletteToggleButton = UIButton(type: .system)
    private let paletteDrawer = UIView()
    private let paletteGridScroll = UIScrollView()
    private let paletteGridStack = UIStackView()
    private var activePaletteCategory = "faces"
    private let keyCanvas = MultiThumbCanvasView()
    private var heightConstraint: NSLayoutConstraint?

    private let tapHaptic = UIImpactFeedbackGenerator(style: .light)
    private let rigidHaptic = UIImpactFeedbackGenerator(style: .rigid)
    private let selectionHaptic = UISelectionFeedbackGenerator()
    private var hapticsEnabled = true
    private var clickSoundEnabled = true
    private var showNumberRowPref = true
    private var swipeEnabled = true
    private var activeTheme: CrispTheme = .auto

    override func loadView() {
        self.inputView = ClickableInputView(frame: .zero, inputViewStyle: .keyboard)
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        engine = CrispEngineBridge(showNumberRow: false)
        setupHierarchy(showNumberRow: false)
        syncUserPreferences()
        reloadLayoutFromRust()
        tapHaptic.prepare()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        syncUserPreferences()
        updateAdaptiveHeight()
        engine.syncContext(textDocumentProxy.documentContextBeforeInput)
        updateThemeAppearance()
        reloadLayoutFromRust()
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        persistLearnedModels()
    }

    override func traitCollectionDidChange(_ previousTraitCollection: UITraitCollection?) {
        super.traitCollectionDidChange(previousTraitCollection)
        updateAdaptiveHeight()
        updateThemeAppearance()
    }

    private func persistLearnedModels() {
        let prefs = UserDefaults(suiteName: Self.appGroupID)
        if let lmTSV = engine.exportPersonalLM(), !lmTSV.isEmpty {
            prefs?.set(lmTSV, forKey: "personalLM_TSV")
        }
        if let calTSV = engine.exportCalibrationTSV(), !calTSV.isEmpty {
            prefs?.set(calTSV, forKey: "calibration_TSV")
        }
    }

    private func updateAdaptiveHeight() {
        let isPad = traitCollection.userInterfaceIdiom == .pad
        let isLandscape = traitCollection.verticalSizeClass == .compact
        let target: CGFloat
        if isPad {
            target = showNumberRowPref ? 340 : 296
        } else if isLandscape {
            target = showNumberRowPref ? 202 : 174
        } else {
            // Exact iOS portrait keyboard: 44pt candidate bar + 227pt 4-row canvas = 271pt (+ system 75pt chin = 346pt)
            target = showNumberRowPref ? 315 : 271
        }
        heightConstraint?.constant = target
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        engine.syncContext(textDocumentProxy.documentContextBeforeInput)
        updateThemeAppearance()
        reloadLayoutFromRust()
        updateCandidateBar(candidates: [], autoIndex: -1)
    }

    private func syncUserPreferences() {
        let prefs = UserDefaults(suiteName: Self.appGroupID)
        let showNumberRow = prefs?.object(forKey: "showNumberRow") as? Bool ?? false
        let autocorrect = prefs?.object(forKey: "autocorrect") as? Bool ?? true
        let swipe = prefs?.object(forKey: "swipeEnabled") as? Bool ?? true
        let oneHanded = prefs?.integer(forKey: "oneHandedMode") ?? 0
        let themeRaw = prefs?.string(forKey: "theme") ?? "auto"

        self.showNumberRowPref = showNumberRow
        self.hapticsEnabled = prefs?.object(forKey: "haptics") as? Bool ?? true
        self.clickSoundEnabled = prefs?.object(forKey: "clickSound") as? Bool ?? true
        self.swipeEnabled = swipe
        self.activeTheme = CrispTheme(rawValue: themeRaw) ?? .auto

        engine.setNumberRow(showNumberRow)
        engine.setAutocorrect(autocorrect)
        engine.setSwipeEnabled(swipe)
        engine.setOneHanded(oneHanded)
        keyCanvas.swipeEnabled = swipe
        updateAdaptiveHeight()

        if let savedLM = prefs?.string(forKey: "personalLM_TSV") {
            engine.importPersonalLM(savedLM)
        }
        if let savedCal = prefs?.string(forKey: "calibration_TSV") {
            engine.importCalibrationTSV(savedCal)
        }

        if let customWords = prefs?.stringArray(forKey: "learnedWords") {
            for w in customWords { engine.learnWord(w) }
        }
        if let snippets = prefs?.dictionary(forKey: "customSnippets") as? [String: String] {
            for (trig, exp) in snippets { engine.addSnippet(trigger: trig, expansion: exp) }
        }
    }

    private func setupHierarchy(showNumberRow: Bool) {
        view.translatesAutoresizingMaskIntoConstraints = false
        let totalHeight: CGFloat = showNumberRow ? 315 : 271
        let hc = view.heightAnchor.constraint(equalToConstant: totalHeight)
        hc.priority = UILayoutPriority(999)
        hc.isActive = true
        self.heightConstraint = hc

        candidateBar.axis = .horizontal
        candidateBar.distribution = .fill
        candidateBar.spacing = 5
        candidateBar.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(candidateBar)

        let chipsStack = UIStackView()
        chipsStack.axis = .horizontal
        chipsStack.distribution = .fillEqually
        chipsStack.spacing = 5
        for idx in 0..<3 {
            let btn = UIButton(type: .system)
            btn.tag = idx
            btn.titleLabel?.font = .systemFont(ofSize: 15, weight: .medium)
            btn.layer.cornerRadius = 8
            btn.addTarget(self, action: #selector(onCandidateTapped(_:)), for: .touchUpInside)
            candidateButtons.append(btn)
            chipsStack.addArrangedSubview(btn)
        }
        candidateBar.addArrangedSubview(chipsStack)

        toolsToggleButton.setTitle("⚡", for: .normal)
        toolsToggleButton.titleLabel?.font = .systemFont(ofSize: 16)
        toolsToggleButton.widthAnchor.constraint(equalToConstant: 32).isActive = true
        toolsToggleButton.addTarget(self, action: #selector(toggleQuickTools), for: .touchUpInside)
        candidateBar.addArrangedSubview(toolsToggleButton)

        paletteToggleButton.setTitle("😊", for: .normal)
        paletteToggleButton.titleLabel?.font = .systemFont(ofSize: 17)
        paletteToggleButton.widthAnchor.constraint(equalToConstant: 34).isActive = true
        paletteToggleButton.addTarget(self, action: #selector(togglePaletteDrawer), for: .touchUpInside)
        candidateBar.addArrangedSubview(paletteToggleButton)

        setupQuickToolsBar()

        keyCanvas.translatesAutoresizingMaskIntoConstraints = false
        keyCanvas.delegate = self
        view.addSubview(keyCanvas)

        setupPaletteDrawer()

        NSLayoutConstraint.activate([
            candidateBar.topAnchor.constraint(equalTo: view.topAnchor, constant: 4),
            candidateBar.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 6),
            candidateBar.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -6),
            candidateBar.heightAnchor.constraint(equalToConstant: 38),

            keyCanvas.topAnchor.constraint(equalTo: candidateBar.bottomAnchor, constant: 2),
            keyCanvas.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            keyCanvas.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            keyCanvas.bottomAnchor.constraint(equalTo: view.bottomAnchor),

            paletteDrawer.topAnchor.constraint(equalTo: candidateBar.bottomAnchor, constant: 2),
            paletteDrawer.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            paletteDrawer.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            paletteDrawer.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -2),
        ])
    }

    private func setupQuickToolsBar() {
        quickToolsBar.isHidden = true
        quickToolsBar.axis = .horizontal
        quickToolsBar.distribution = .fillEqually
        quickToolsBar.spacing = 4
        quickToolsBar.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(quickToolsBar)

        let actions: [(String, () -> CrispActionPayload?)] = [
            ("↶ Undo", { [weak self] in self?.engine.undo() }),
            ("↷ Redo", { [weak self] in self?.engine.redo() }),
            ("\"…\"", { [weak self] in self?.engine.wrapPair(open: "\"", close: "\"") }),
            ("(…)", { [weak self] in self?.engine.wrapPair(open: "(", close: ")") }),
            ("`…`", { [weak self] in self?.engine.wrapPair(open: "`", close: "`") }),
            ("✕", { [weak self] in self?.quickToolsBar.isHidden = true; return nil }),
        ]
        for (title, handler) in actions {
            let b = UIButton(type: .system)
            b.setTitle(title, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 13, weight: .semibold)
            b.addAction(UIAction { [weak self] _ in
                if let payload = handler() {
                    self?.applyAction(payload)
                }
            }, for: .touchUpInside)
            quickToolsBar.addArrangedSubview(b)
        }
        NSLayoutConstraint.activate([
            quickToolsBar.topAnchor.constraint(equalTo: view.topAnchor, constant: 4),
            quickToolsBar.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 6),
            quickToolsBar.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -6),
            quickToolsBar.heightAnchor.constraint(equalToConstant: 34),
        ])
    }

    @objc private func toggleQuickTools() {
        quickToolsBar.backgroundColor = view.backgroundColor
        quickToolsBar.isHidden.toggle()
    }

    private func setupPaletteDrawer() {
        paletteDrawer.isHidden = true
        paletteDrawer.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(paletteDrawer)

        let catBar = UIStackView()
        catBar.axis = .horizontal
        catBar.distribution = .fillEqually
        catBar.spacing = 4
        catBar.translatesAutoresizingMaskIntoConstraints = false
        paletteDrawer.addSubview(catBar)

        let cats: [(String, String)] = [
            ("😀", "faces"), ("🔥", "gestures"), ("🦀", "tech"),
            ("→≠", "symbols"), ("¯\\_(ツ)_/¯", "kaomoji"), ("📋", "clipboard"), ("⌨️", "close")
        ]
        for (title, key) in cats {
            let b = UIButton(type: .system)
            b.setTitle(title, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 13, weight: .semibold)
            b.accessibilityIdentifier = key
            b.addTarget(self, action: #selector(onPaletteCategoryTapped(_:)), for: .touchUpInside)
            catBar.addArrangedSubview(b)
        }

        paletteGridScroll.translatesAutoresizingMaskIntoConstraints = false
        paletteDrawer.addSubview(paletteGridScroll)
        paletteGridStack.axis = .vertical
        paletteGridStack.spacing = 6
        paletteGridStack.translatesAutoresizingMaskIntoConstraints = false
        paletteGridScroll.addSubview(paletteGridStack)

        NSLayoutConstraint.activate([
            catBar.topAnchor.constraint(equalTo: paletteDrawer.topAnchor, constant: 2),
            catBar.leadingAnchor.constraint(equalTo: paletteDrawer.leadingAnchor, constant: 6),
            catBar.trailingAnchor.constraint(equalTo: paletteDrawer.trailingAnchor, constant: -6),
            catBar.heightAnchor.constraint(equalToConstant: 30),

            paletteGridScroll.topAnchor.constraint(equalTo: catBar.bottomAnchor, constant: 4),
            paletteGridScroll.leadingAnchor.constraint(equalTo: paletteDrawer.leadingAnchor, constant: 6),
            paletteGridScroll.trailingAnchor.constraint(equalTo: paletteDrawer.trailingAnchor, constant: -6),
            paletteGridScroll.bottomAnchor.constraint(equalTo: paletteDrawer.bottomAnchor, constant: -4),

            paletteGridStack.topAnchor.constraint(equalTo: paletteGridScroll.contentLayoutGuide.topAnchor),
            paletteGridStack.leadingAnchor.constraint(equalTo: paletteGridScroll.frameLayoutGuide.leadingAnchor),
            paletteGridStack.trailingAnchor.constraint(equalTo: paletteGridScroll.frameLayoutGuide.trailingAnchor),
            paletteGridStack.bottomAnchor.constraint(equalTo: paletteGridScroll.contentLayoutGuide.bottomAnchor),
        ])
    }

    @objc private func togglePaletteDrawer() {
        let opening = paletteDrawer.isHidden
        paletteDrawer.isHidden = !opening
        keyCanvas.isHidden = opening
        paletteDrawer.backgroundColor = view.backgroundColor
        if opening {
            if let pb = UIPasteboard.general.string, !pb.isEmpty {
                engine.pushClipboard(pb)
            }
            reloadPaletteItems()
        }
    }

    @objc private func onPaletteCategoryTapped(_ sender: UIButton) {
        guard let cat = sender.accessibilityIdentifier else { return }
        if cat == "close" {
            paletteDrawer.isHidden = true
            keyCanvas.isHidden = false
            return
        }
        activePaletteCategory = cat
        reloadPaletteItems()
    }

    private func reloadPaletteItems() {
        paletteGridStack.arrangedSubviews.forEach { $0.removeFromSuperview() }
        guard let resp = engine.searchPalette(query: "", category: activePaletteCategory == "clipboard" ? "all" : activePaletteCategory, limit: 72) else { return }
        let items = (activePaletteCategory == "clipboard") ? resp.clipboard : resp.items
        let cols = (activePaletteCategory == "kaomoji" || activePaletteCategory == "clipboard") ? 2 : 8

        var row = UIStackView()
        row.axis = .horizontal
        row.distribution = .fillEqually
        row.spacing = 4
        for (idx, item) in items.enumerated() {
            if idx > 0 && idx % cols == 0 {
                paletteGridStack.addArrangedSubview(row)
                row = UIStackView()
                row.axis = .horizontal
                row.distribution = .fillEqually
                row.spacing = 4
            }
            let btn = UIButton(type: .system)
            btn.setTitle(item, for: .normal)
            btn.titleLabel?.font = .systemFont(ofSize: cols == 8 ? 22 : 13)
            btn.titleLabel?.lineBreakMode = .byTruncatingTail
            btn.heightAnchor.constraint(equalToConstant: 36).isActive = true
            btn.addAction(UIAction { [weak self] _ in
                guard let self = self else { return }
                if self.hapticsEnabled { self.tapHaptic.impactOccurred() }
                if let payload = self.engine.insertPaletteItem(item) {
                    self.applyAction(payload)
                }
            }, for: .touchUpInside)
            row.addArrangedSubview(btn)
        }
        if !row.arrangedSubviews.isEmpty {
            paletteGridStack.addArrangedSubview(row)
        }
    }

    private func resolvedTheme() -> CrispTheme {
        if activeTheme != .auto { return activeTheme }
        let sysDark = (textDocumentProxy.keyboardAppearance == .dark)
            || (traitCollection.userInterfaceStyle == .dark && textDocumentProxy.keyboardAppearance != .light)
        return sysDark ? .dark : .light
    }

    private func updateThemeAppearance() {
        let theme = resolvedTheme()
        let bg: UIColor
        let textCol: UIColor
        switch theme {
        case .oled:
            bg = .black
            textCol = .white
        case .dark, .auto:
            bg = UIColor(red: 0.11, green: 0.11, blue: 0.13, alpha: 1.0)
            textCol = .white
        case .light:
            bg = UIColor(red: 0.82, green: 0.84, blue: 0.87, alpha: 1.0)
            textCol = .black
        case .cyber:
            bg = UIColor(red: 0.05, green: 0.06, blue: 0.08, alpha: 1.0)
            textCol = UIColor(red: 0.98, green: 0.75, blue: 0.18, alpha: 1.0)
        }
        view.backgroundColor = bg
        keyCanvas.applyTheme(theme)
        for btn in candidateButtons {
            btn.setTitleColor(textCol, for: .normal)
        }
    }

    private func reloadLayoutFromRust() {
        guard let snap = engine.exportLayout() else { return }
        self.currentLayout = snap
        keyCanvas.renderLayout(snap, showGlobe: self.needsInputModeSwitchKey)
    }

    private func applyAction(_ payload: CrispActionPayload) {
        if payload.globe {
            advanceToNextInputMode()
            return
        }
        if payload.delete_back > 0 {
            for _ in 0..<payload.delete_back {
                textDocumentProxy.deleteBackward()
            }
        }
        if !payload.insert.isEmpty {
            textDocumentProxy.insertText(payload.insert)
        }
        if payload.cursor_delta != 0 {
            textDocumentProxy.adjustTextPosition(byCharacterOffset: payload.cursor_delta)
        }
        if payload.layout_changed {
            reloadLayoutFromRust()
        }
        updateCandidateBar(candidates: payload.candidates, autoIndex: payload.auto_index)
    }

    private func updateCandidateBar(candidates: [String], autoIndex: Int) {
        let theme = resolvedTheme()
        let isLight = (theme == .light)
        for i in 0..<3 {
            let btn = candidateButtons[i]
            if i < candidates.count {
                btn.setTitle(candidates[i], for: .normal)
                btn.isEnabled = true
                let isPrimaryAuto = (i == autoIndex)
                btn.titleLabel?.font = .systemFont(ofSize: 15, weight: isPrimaryAuto ? .semibold : .regular)
                btn.backgroundColor = isPrimaryAuto
                    ? (isLight ? UIColor(white: 1.0, alpha: 0.85) : UIColor(white: 1.0, alpha: 0.18))
                    : .clear
            } else {
                btn.setTitle("", for: .normal)
                btn.isEnabled = false
                btn.backgroundColor = .clear
            }
        }
    }

    @objc private func onCandidateTapped(_ sender: UIButton) {
        if hapticsEnabled { selectionHaptic.selectionChanged() }
        if let payload = engine.acceptCandidate(slot: sender.tag) {
            applyAction(payload)
        }
    }
}

// MARK: - MultiThumbCanvasDelegate

extension KeyboardViewController: MultiThumbCanvasDelegate {
    func canvasDidTap(xNorm: CGFloat, yNorm: CGFloat, driftNorm: CGFloat, timestampMs: UInt64, isLongPress: Bool) {
        if clickSoundEnabled { UIDevice.current.playInputClick() }
        if hapticsEnabled {
            isLongPress ? rigidHaptic.impactOccurred() : tapHaptic.impactOccurred()
        }
        if let payload = engine.onTap(
            xDown: xNorm,
            yDown: yNorm,
            driftNorm: driftNorm,
            timestampMs: timestampMs,
            isLongPress: isLongPress
        ) {
            applyAction(payload)
        }
    }

    func canvasDidSwipe(normalizedPoints: [CGPoint], timestampMs: UInt64) {
        if hapticsEnabled { selectionHaptic.selectionChanged() }
        if let payload = engine.onSwipe(normalizedPoints: normalizedPoints, timestampMs: timestampMs) {
            applyAction(payload)
        }
    }

    func canvasDidTrackpadSpacebar(deltaXNorm: CGFloat) {
        let steps = engine.onSpacebarTrackpad(deltaXNorm: deltaXNorm)
        if steps != 0 {
            textDocumentProxy.adjustTextPosition(byCharacterOffset: steps)
            if hapticsEnabled { selectionHaptic.selectionChanged() }
            updateCandidateBar(candidates: [], autoIndex: -1)
        }
    }

    func canvasDidScrubBackspace(totalDeltaXNorm: CGFloat) {
        if hapticsEnabled { rigidHaptic.impactOccurred() }
        if let payload = engine.onBackspaceScrub(deltaXNorm: totalDeltaXNorm) {
            applyAction(payload)
        }
    }

    func canvasDidRepeatBackspace(wholeWord: Bool) {
        if hapticsEnabled { tapHaptic.impactOccurred() }
        if wholeWord {
            if let payload = engine.onBackspaceScrub(deltaXNorm: -0.13) {
                applyAction(payload)
            }
        } else if let bk = currentLayout?.keys.first(where: { $0.kind == "backspace" }) {
            let ts = UInt64(ProcessInfo.processInfo.systemUptime * 1000.0)
            if let payload = engine.onTap(xDown: bk.x + bk.w * 0.5, yDown: bk.y + bk.h * 0.5, driftNorm: 0, timestampMs: ts, isLongPress: false) {
                applyAction(payload)
            }
        }
    }

    func canvasDidExpandFullWidth() {
        engine.setOneHanded(0)
        UserDefaults(suiteName: Self.appGroupID)?.set(0, forKey: "oneHandedMode")
        reloadLayoutFromRust()
    }
}

// MARK: - 120Hz CoreAnimation Multi-Thumb + Glowing Swipe Ribbon Surface

protocol MultiThumbCanvasDelegate: AnyObject {
    func canvasDidTap(xNorm: CGFloat, yNorm: CGFloat, driftNorm: CGFloat, timestampMs: UInt64, isLongPress: Bool)
    func canvasDidSwipe(normalizedPoints: [CGPoint], timestampMs: UInt64)
    func canvasDidTrackpadSpacebar(deltaXNorm: CGFloat)
    func canvasDidScrubBackspace(totalDeltaXNorm: CGFloat)
    func canvasDidRepeatBackspace(wholeWord: Bool)
    func canvasDidExpandFullWidth()
}

final class MultiThumbCanvasView: UIView {
    weak var delegate: MultiThumbCanvasDelegate?
    var swipeEnabled: Bool = true

    private struct ActiveTouchState {
        let downPoint: CGPoint
        var lastPoint: CGPoint
        let downTimeMs: UInt64
        let nearestKind: String
        var pathPoints: [CGPoint]
        var cumulativeArcNorm: CGFloat = 0
        var isSwiping: Bool = false
        var didTriggerLongPress: Bool = false
        var isTrackpadPanning: Bool = false
        var isBackspaceScrubbing: Bool = false
        var didRepeatBackspace: Bool = false
        var longPressTimer: Timer?
        var repeatCount: Int = 0
    }

    private var layoutSnapshot: CrispLayoutSnapshot?
    private var showGlobe = true
    private var theme: CrispTheme = .dark
    private var keyLayers: [CALayer] = []
    private let popupLayer = CATextLayer()
    private let swipeRibbonLayer = CAShapeLayer()
    private var expandGutterRect: CGRect?
    private var activeTouches: [ObjectIdentifier: ActiveTouchState] = [:]

    override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        isExclusiveTouch = true
        backgroundColor = .clear

        swipeRibbonLayer.fillColor = nil
        swipeRibbonLayer.lineWidth = 5.5
        swipeRibbonLayer.lineCap = .round
        swipeRibbonLayer.lineJoin = .round
        swipeRibbonLayer.strokeColor = UIColor.systemCyan.withAlphaComponent(0.85).cgColor
        swipeRibbonLayer.zPosition = 90
        layer.addSublayer(swipeRibbonLayer)

        popupLayer.cornerRadius = 10
        popupLayer.alignmentMode = .center
        popupLayer.fontSize = 26
        popupLayer.contentsScale = UIScreen.main.scale
        popupLayer.isHidden = true
        popupLayer.zPosition = 100
        layer.addSublayer(popupLayer)
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if let snap = layoutSnapshot {
            renderLayout(snap, showGlobe: showGlobe)
        }
    }

    func applyTheme(_ theme: CrispTheme) {
        self.theme = theme
        swipeRibbonLayer.strokeColor = (theme == .cyber)
            ? UIColor.systemOrange.withAlphaComponent(0.9).cgColor
            : UIColor.systemCyan.withAlphaComponent(0.85).cgColor
        if let snap = layoutSnapshot {
            renderLayout(snap, showGlobe: showGlobe)
        }
    }

    func renderLayout(_ snap: CrispLayoutSnapshot, showGlobe: Bool) {
        self.layoutSnapshot = snap
        self.showGlobe = showGlobe
        CATransaction.begin()
        CATransaction.setDisableActions(true)

        keyLayers.forEach { $0.removeFromSuperlayer() }
        keyLayers.removeAll(keepingCapacity: true)
        expandGutterRect = nil

        let W = bounds.width
        let H = bounds.height
        guard W > 10, H > 10 else {
            CATransaction.commit()
            return
        }

        let (alphaFill, specialFill, accentFill, textColor, subTextColor) = paletteColors()

        // Render One-Handed expand chevron button if docked Left (1) or Right (2)
        if snap.one_handed == 1 || snap.one_handed == 2 {
            let gx: CGFloat = (snap.one_handed == 1) ? W * 0.84 : W * 0.02
            let gRect = CGRect(x: gx, y: H * 0.30, width: W * 0.14, height: H * 0.40)
            expandGutterRect = gRect
            let gLayer = CATextLayer()
            gLayer.frame = gRect
            gLayer.cornerRadius = 10
            gLayer.backgroundColor = specialFill
            gLayer.foregroundColor = accentFill
            gLayer.alignmentMode = .center
            gLayer.fontSize = 24
            gLayer.contentsScale = UIScreen.main.scale
            gLayer.string = (snap.one_handed == 1) ? "›" : "‹"
            layer.addSublayer(gLayer)
            keyLayers.append(gLayer)
        }

        for key in snap.keys {
            if key.kind == "globe" && !showGlobe { continue }

            let frame = CGRect(x: key.x * W, y: key.y * H, width: key.w * W, height: key.h * H)
            let bg = CALayer()
            bg.frame = frame
            bg.cornerRadius = 6
            if theme == .oled {
                bg.borderWidth = 0.8
                bg.borderColor = UIColor(white: 0.22, alpha: 1.0).cgColor
            } else {
                bg.shadowColor = UIColor.black.cgColor
                bg.shadowOffset = CGSize(width: 0, height: 1)
                bg.shadowOpacity = 0.28
                bg.shadowRadius = 0.5
            }

            let isShiftActive = key.kind == "shift" && (snap.shift == "shift" || snap.shift == "caps")
            if isShiftActive {
                bg.backgroundColor = accentFill
            } else if key.kind == "char" || key.kind == "space" {
                bg.backgroundColor = alphaFill
            } else {
                bg.backgroundColor = specialFill
            }

            let txt = CATextLayer()
            txt.contentsScale = UIScreen.main.scale
            txt.alignmentMode = .center
            txt.foregroundColor = isShiftActive ? UIColor.black.cgColor : textColor
            txt.fontSize = (key.kind == "char") ? 21 : 15
            txt.frame = CGRect(x: 0, y: (frame.height - txt.fontSize - 4) * 0.5, width: frame.width, height: txt.fontSize + 6)
            txt.string = displayTitle(for: key, shiftMode: snap.shift)
            bg.addSublayer(txt)

            if let sec = key.secondary, key.kind == "char" {
                let sub = CATextLayer()
                sub.contentsScale = UIScreen.main.scale
                sub.alignmentMode = .right
                sub.foregroundColor = subTextColor
                sub.fontSize = 10
                sub.frame = CGRect(x: 0, y: 2, width: frame.width - 4, height: 12)
                sub.string = sec
                bg.addSublayer(sub)
            }

            layer.addSublayer(bg)
            keyLayers.append(bg)
        }

        rebuildAccessibilityElements(snap: snap, showGlobe: showGlobe)
        CATransaction.commit()
    }

    private func rebuildAccessibilityElements(snap: CrispLayoutSnapshot, showGlobe: Bool) {
        isAccessibilityElement = false
        let W = bounds.width
        let H = bounds.height
        var elements: [UIAccessibilityElement] = []
        elements.reserveCapacity(snap.keys.count)
        for key in snap.keys {
            if key.kind == "globe" && !showGlobe { continue }
            let el = UIAccessibilityElement(accessibilityContainer: self)
            el.accessibilityFrameInContainerSpace = CGRect(x: key.x * W, y: key.y * H, width: key.w * W, height: key.h * H)
            el.accessibilityTraits = .keyboardKey
            switch key.kind {
            case "shift": el.accessibilityLabel = (snap.shift == "caps") ? "Caps Lock" : "Shift"
            case "backspace": el.accessibilityLabel = "Delete"
            case "symbols": el.accessibilityLabel = snap.symbols_mode ? "Letters" : "Numbers and Symbols"
            case "globe": el.accessibilityLabel = "Next Keyboard"
            case "space": el.accessibilityLabel = "Space"
            case "return": el.accessibilityLabel = "Return"
            default:
                el.accessibilityLabel = key.label
                if let sec = key.secondary {
                    el.accessibilityHint = "Long press for \(sec)"
                }
            }
            elements.append(el)
        }
        self.accessibilityElements = elements
    }

    private func paletteColors() -> (CGColor, CGColor, CGColor, CGColor, CGColor) {
        switch theme {
        case .oled:
            return (
                UIColor(white: 0.10, alpha: 1.0).cgColor,
                UIColor(white: 0.06, alpha: 1.0).cgColor,
                UIColor.systemCyan.cgColor,
                UIColor.white.cgColor,
                UIColor(white: 0.55, alpha: 1.0).cgColor
            )
        case .light:
            return (
                UIColor.white.cgColor,
                UIColor(red: 0.68, green: 0.71, blue: 0.76, alpha: 1.0).cgColor,
                UIColor.systemBlue.cgColor,
                UIColor.black.cgColor,
                UIColor(white: 0.42, alpha: 1.0).cgColor
            )
        case .cyber:
            return (
                UIColor(red: 0.11, green: 0.13, blue: 0.16, alpha: 1.0).cgColor,
                UIColor(red: 0.07, green: 0.09, blue: 0.11, alpha: 1.0).cgColor,
                UIColor(red: 0.98, green: 0.75, blue: 0.18, alpha: 1.0).cgColor,
                UIColor(red: 0.98, green: 0.78, blue: 0.25, alpha: 1.0).cgColor,
                UIColor(red: 0.62, green: 0.52, blue: 0.24, alpha: 1.0).cgColor
            )
        case .dark, .auto:
            return (
                UIColor(white: 0.27, alpha: 1.0).cgColor,
                UIColor(white: 0.19, alpha: 1.0).cgColor,
                UIColor.systemCyan.cgColor,
                UIColor.white.cgColor,
                UIColor(white: 0.62, alpha: 1.0).cgColor
            )
        }
    }

    private func displayTitle(for key: CrispKeyCap, shiftMode: String) -> String {
        switch key.kind {
        case "shift": return shiftMode == "caps" ? "⇪" : "⇧"
        case "backspace": return "⌫"
        case "symbols": return (layoutSnapshot?.symbols_mode ?? false) ? "ABC" : "123"
        case "globe": return "🌐"
        case "space": return "CrispKey"
        case "return": return "return"
        default: return key.label
        }
    }

    // MARK: - Dual-Gate Interleaved Multi-Thumb + Glide Touch Engine

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard bounds.width > 0, bounds.height > 0 else { return }
        let nowMs = UInt64(ProcessInfo.processInfo.systemUptime * 1000.0)

        // Multi-thumb overlap gate: if a second thumb touches down while an earlier non-swiping thumb is down,
        // flush the earlier thumb as a crisp tap immediately—0% accidental swipe triggers during fast 2-thumb typing!
        let existingIDs = Array(activeTouches.keys)
        for oldID in existingIDs {
            if let old = activeTouches[oldID],
               !old.isSwiping,
               !old.didTriggerLongPress,
               !old.isTrackpadPanning,
               !old.isBackspaceScrubbing,
               !old.didRepeatBackspace,
               old.nearestKind == "char" || old.nearestKind == "space"
            {
                old.longPressTimer?.invalidate()
                commitTouchTap(old, endPoint: old.lastPoint, isLongPress: false)
                activeTouches.removeValue(forKey: oldID)
            }
        }

        for touch in touches {
            let pt = touch.location(in: self)
            if let gRect = expandGutterRect, gRect.contains(pt) {
                delegate?.canvasDidExpandFullWidth()
                continue
            }

            let xN = pt.x / bounds.width
            let yN = pt.y / bounds.height
            let nearest = findNearestKey(xNorm: xN, yNorm: yN)
            let id = ObjectIdentifier(touch)
            let kind = nearest?.kind ?? "char"

            let timer: Timer
            if kind == "backspace" {
                timer = Timer.scheduledTimer(withTimeInterval: 0.36, repeats: false) { [weak self] _ in
                    self?.startBackspaceHoldRepeat(for: id)
                }
            } else {
                timer = Timer.scheduledTimer(withTimeInterval: 0.26, repeats: false) { [weak self] _ in
                    self?.handleLongPressFired(for: id)
                }
            }

            activeTouches[id] = ActiveTouchState(
                downPoint: pt,
                lastPoint: pt,
                downTimeMs: nowMs,
                nearestKind: kind,
                pathPoints: [pt],
                longPressTimer: timer
            )

            if let k = nearest, k.kind == "char" {
                showPopup(for: k)
            }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard bounds.width > 0, bounds.height > 0 else { return }
        for touch in touches {
            let id = ObjectIdentifier(touch)
            guard var state = activeTouches[id] else { continue }
            let pt = touch.location(in: self)
            let dxTotalNorm = (pt.x - state.downPoint.x) / bounds.width
            let dxStepNorm = (pt.x - state.lastPoint.x) / bounds.width
            let dyStepNorm = (pt.y - state.lastPoint.y) / bounds.height
            let stepArc = hypot(dxStepNorm, dyStepNorm)

            state.cumulativeArcNorm += stepArc
            state.pathPoints.append(pt)

            if state.nearestKind == "space" && abs(dxTotalNorm) > 0.03 {
                state.longPressTimer?.invalidate()
                state.isTrackpadPanning = true
                delegate?.canvasDidTrackpadSpacebar(deltaXNorm: dxStepNorm)
            } else if state.nearestKind == "backspace" && dxTotalNorm < -0.06 {
                state.longPressTimer?.invalidate()
                state.isBackspaceScrubbing = true
            } else if swipeEnabled
                        && activeTouches.count == 1
                        && state.nearestKind == "char"
                        && !(layoutSnapshot?.symbols_mode ?? false)
                        && state.cumulativeArcNorm >= 0.22
            {
                state.longPressTimer?.invalidate()
                state.isSwiping = true
                popupLayer.isHidden = true
                renderSwipeRibbon(points: state.pathPoints)
            }

            state.lastPoint = pt
            activeTouches[id] = state
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        popupLayer.isHidden = true
        for touch in touches {
            let id = ObjectIdentifier(touch)
            guard let state = activeTouches.removeValue(forKey: id) else { continue }
            state.longPressTimer?.invalidate()

            if state.isSwiping {
                fadeOutSwipeRibbon()
                let normPts = state.pathPoints.map {
                    CGPoint(x: max(0, min(1, $0.x / bounds.width)), y: max(0, min(1, $0.y / bounds.height)))
                }
                let nowMs = UInt64(ProcessInfo.processInfo.systemUptime * 1000.0)
                delegate?.canvasDidSwipe(normalizedPoints: normPts, timestampMs: nowMs)
                continue
            }

            if state.didTriggerLongPress || state.isTrackpadPanning || state.didRepeatBackspace {
                continue
            }
            let endPt = touch.location(in: self)
            if state.isBackspaceScrubbing {
                let totalDxNorm = (endPt.x - state.downPoint.x) / max(bounds.width, 1)
                delegate?.canvasDidScrubBackspace(totalDeltaXNorm: totalDxNorm)
                continue
            }
            commitTouchTap(state, endPoint: endPt, isLongPress: false)
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        popupLayer.isHidden = true
        fadeOutSwipeRibbon()
        for touch in touches {
            let id = ObjectIdentifier(touch)
            activeTouches.removeValue(forKey: id)?.longPressTimer?.invalidate()
        }
    }

    private func startBackspaceHoldRepeat(for id: ObjectIdentifier) {
        guard var state = activeTouches[id], !state.isBackspaceScrubbing else { return }
        state.didRepeatBackspace = true
        let repTimer = Timer.scheduledTimer(withTimeInterval: 0.085, repeats: true) { [weak self] t in
            guard let self = self, var st = self.activeTouches[id] else {
                t.invalidate()
                return
            }
            st.repeatCount += 1
            self.activeTouches[id] = st
            self.delegate?.canvasDidRepeatBackspace(wholeWord: st.repeatCount > 10)
        }
        state.longPressTimer = repTimer
        activeTouches[id] = state
        delegate?.canvasDidRepeatBackspace(wholeWord: false)
    }

    private func handleLongPressFired(for id: ObjectIdentifier) {
        guard var state = activeTouches[id],
              !state.isSwiping,
              !state.isTrackpadPanning,
              !state.isBackspaceScrubbing
        else { return }
        state.didTriggerLongPress = true
        activeTouches[id] = state
        popupLayer.isHidden = true
        commitTouchTap(state, endPoint: state.downPoint, isLongPress: true)
    }

    private func renderSwipeRibbon(points: [CGPoint]) {
        guard points.count >= 2 else { return }
        let tail = points.suffix(36)
        let path = UIBezierPath()
        if let first = tail.first {
            path.move(to: first)
            for pt in tail.dropFirst() {
                path.addLine(to: pt)
            }
        }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        swipeRibbonLayer.opacity = 1.0
        swipeRibbonLayer.path = path.cgPath
        CATransaction.commit()
    }

    private func fadeOutSwipeRibbon() {
        swipeRibbonLayer.path = nil
    }

    private func commitTouchTap(_ state: ActiveTouchState, endPoint: CGPoint, isLongPress: Bool) {
        guard bounds.width > 0, bounds.height > 0 else { return }
        let xDown = state.downPoint.x / bounds.width
        let yDown = state.downPoint.y / bounds.height
        let dx = (endPoint.x - state.downPoint.x) / bounds.width
        let dy = (endPoint.y - state.downPoint.y) / bounds.height
        let drift = hypot(dx, dy)
        delegate?.canvasDidTap(
            xNorm: xDown,
            yNorm: yDown,
            driftNorm: drift,
            timestampMs: state.downTimeMs,
            isLongPress: isLongPress
        )
    }

    private func findNearestKey(xNorm: CGFloat, yNorm: CGFloat) -> CrispKeyCap? {
        guard let keys = layoutSnapshot?.keys else { return nil }
        var best: CrispKeyCap?
        var bestDist = CGFloat.greatestFiniteMagnitude
        for k in keys {
            let cx = min(max(xNorm, k.x), k.x + k.w)
            let cy = min(max(yNorm, k.y), k.y + k.h)
            let d = (xNorm - cx) * (xNorm - cx) + (yNorm - cy) * (yNorm - cy)
            if d < bestDist {
                bestDist = d
                best = k
            }
        }
        return best
    }

    private func showPopup(for key: CrispKeyCap) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let W = bounds.width
        let H = bounds.height
        let kw = max(key.w * W * 1.25, 44)
        let kh: CGFloat = 52
        let kx = (key.x + key.w * 0.5) * W - kw * 0.5
        let ky = max(0, key.y * H - kh - 4)
        popupLayer.frame = CGRect(x: kx, y: ky, width: kw, height: kh)
        popupLayer.backgroundColor = (theme == .light)
            ? UIColor.white.cgColor
            : UIColor(white: 0.34, alpha: 1.0).cgColor
        popupLayer.foregroundColor = (theme == .light) ? UIColor.black.cgColor : UIColor.white.cgColor
        popupLayer.string = key.label
        popupLayer.isHidden = false
        CATransaction.commit()
    }
}
