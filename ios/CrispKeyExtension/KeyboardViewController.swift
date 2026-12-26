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

/// Passive full-surface touch spy that observes EVERY raw UITouch anywhere on the keyboard
/// without delaying or cancelling any touch delivery.
final class RawTouchSpyGestureRecognizer: UIGestureRecognizer {
    var onRawTouchBegan: ((CGPoint) -> Void)?
    var onRawTouchEnded: ((CGPoint, Bool) -> Void)?

    override init(target: Any?, action: Selector?) {
        super.init(target: target, action: action)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let v = view else { return }
        for t in touches {
            onRawTouchBegan?(t.location(in: v))
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let v = view else { return }
        for t in touches {
            onRawTouchEnded?(t.location(in: v), false)
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let v = view else { return }
        for t in touches {
            onRawTouchEnded?(t.location(in: v), true)
        }
    }

    override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool { false }
    override func canBePrevented(by preventingGestureRecognizer: UIGestureRecognizer) -> Bool { false }
}

final class KeyboardViewController: UIInputViewController {
    private static let appGroupID = "group.dev.crispkey.shared"

    private var engine: CrispEngineBridge!
    private var currentLayout: CrispLayoutSnapshot?

    private let candidateBar = UIStackView()
    private var candidateButtons: [UIButton] = []
    private var candidateDividers: [UIView] = []
    private var displayedToEngineSlot: [Int] = [0, 1, 2]
    private let diagLabel = UILabel()
    private let diagToggleButton = UIButton(type: .system)
    private var diagnosticsEnabled = true
    private var diagTotalTaps = 0
    private var diagGapTaps = 0
    private var diagRescuedCancels = 0
    private var diagDrops = 0
    private var lastEngineActiveWord: String = ""
    private let toolsToggleButton = UIButton(type: .system)
    private let quickToolsBar = UIStackView()
    private let paletteToggleButton = UIButton(type: .system)
    private let paletteDrawer = UIView()
    private let paletteGridScroll = UIScrollView()
    private let paletteGridStack = UIStackView()
    private var emojiCategoryButtons: [UIButton] = []
    private var activeEmojiCategoryIndex = 0
    private let keyCanvas = MultiThumbCanvasView()
    private var heightConstraint: NSLayoutConstraint?

    private var tapHaptic = UIImpactFeedbackGenerator(style: .light)
    private var missHaptic = UIImpactFeedbackGenerator(style: .heavy)
    private var rigidHaptic = UIImpactFeedbackGenerator(style: .rigid)
    private var selectionHaptic = UISelectionFeedbackGenerator()
    private var lastHapticUptime: TimeInterval = 0
    private var hapticsEnabled = true
    private var clickSoundEnabled = true
    private var showNumberRowPref = true
    private var swipeEnabled = true
    private var activeTheme: CrispTheme = .auto
    private var lastSelfMutationUptime: TimeInterval = 0

    // Explicit Dictionary Management (long-press learn + Tinder-swipe review deck)
    private var userLearnedWords: [String] = []
    private var blockedWords: Set<String> = []
    private var neverAskWords: Set<String> = []
    private var pendingLearnWord: String?
    private let learnPromptBar = UIView()
    private let learnPromptLabel = UILabel()
    private let dictReviewDrawer = UIView()
    private let dictScopeButton = UIButton(type: .system)
    private let dictCountLabel = UILabel()
    private let dictCardView = UIView()
    private let dictCardWordLabel = UILabel()
    private let dictCardBadgeLabel = UILabel()
    private let dictCardStampLabel = UILabel()
    private let dictEmptyLabel = UILabel()
    private var dictDeckWords: [String] = []
    private var dictDeckIndex: Int = 0
    private var dictShowAllMode: Bool = false
    private var dictFetchOffset: Int = 0
    private var dictPrefsLoaded: Bool = false
    private let dictModeSeg = UISegmentedControl(items: ["My Words", "Lab"])
    private let labPanelView = UIStackView()
    private let labEllipticalSwitch = UISwitch()
    private let labDynamicTargetsSwitch = UISwitch()
    private let labRetroBeamSwitch = UISwitch()
    private var labRowLabels: [UILabel] = []
    private var featEllipticalEnabled = true
    private var featDynamicTargetsEnabled = true
    private var featRetroBeamEnabled = true

    // Real-world miss & key-offset telemetry (skips secure/password fields, syncs to Mac Typing Lab)
    private static let telemetryEndpoint = URL(string: "https://vanessas-imac.tail481d58.ts.net/sites/open/typing/api/keyboard-events")!
    private var telemetryQueue: [[String: Any]] = []
    private var telemetryFlushing = false
    private var lastTelemetryFlushUptime: TimeInterval = 0
    private var telemetryBackoffUntil: TimeInterval = 0
    private var telemetryDebounceTimer: Timer?
    private var currentWordGapMisses = 0
    private var currentWordPrev: String = ""
    private var lastCommittedForRetry: String = ""
    private var recentTapsRing: [[String: Any]] = []

    override func loadView() {
        self.inputView = ClickableInputView(frame: .zero, inputViewStyle: .keyboard)
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        engine = CrispEngineBridge(showNumberRow: false)
        setupHierarchy(showNumberRow: false)
        if #available(iOS 17.0, *) {
            registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in
                self.updateThemeAppearance()
            }
        }
        syncUserPreferences()
        loadDictionaryPrefs()
        loadTelemetryQueue()
        reloadLayoutFromRust()
        refreshHapticGenerators()
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(onHostDidBecomeActive),
            name: UIApplication.didBecomeActiveNotification,
            object: nil
        )
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(onHostDidBecomeActive),
            name: Notification.Name("NSExtensionHostDidBecomeActive"),
            object: nil
        )
    }

    deinit {
        NotificationCenter.default.removeObserver(self)
    }

    @objc private func onHostDidBecomeActive() {
        refreshHapticGenerators()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        refreshHapticGenerators()
        syncUserPreferences()
        updateAdaptiveHeight()
        engine.syncContext(textDocumentProxy.documentContextBeforeInput)
        updateThemeAppearance()
        reloadLayoutFromRust()
    }

    private func refreshHapticGenerators() {
        // Recreate view-bound generators every time the keyboard appears so iOS hapticd
        // never gets stuck on a stale XPC session after hide/show or app switches.
        if #available(iOS 17.5, *) {
            tapHaptic = UIImpactFeedbackGenerator(style: .light, view: view)
            missHaptic = UIImpactFeedbackGenerator(style: .heavy, view: view)
            rigidHaptic = UIImpactFeedbackGenerator(style: .rigid, view: view)
            selectionHaptic = UISelectionFeedbackGenerator(view: view)
        } else {
            tapHaptic = UIImpactFeedbackGenerator(style: .light)
            missHaptic = UIImpactFeedbackGenerator(style: .heavy)
            rigidHaptic = UIImpactFeedbackGenerator(style: .rigid)
            selectionHaptic = UISelectionFeedbackGenerator()
        }
        tapHaptic.prepare()
        missHaptic.prepare()
        rigidHaptic.prepare()
        selectionHaptic.prepare()
        lastHapticUptime = ProcessInfo.processInfo.systemUptime
    }

    private func ensureHapticsWarm() {
        let now = ProcessInfo.processInfo.systemUptime
        if now - lastHapticUptime > 12.0 {
            refreshHapticGenerators()
        } else {
            lastHapticUptime = now
        }
    }

    private func fireTapHaptic(intensity: CGFloat = 0.65) {
        guard hapticsEnabled else { return }
        ensureHapticsWarm()
        tapHaptic.impactOccurred(intensity: intensity)
        tapHaptic.prepare()
    }

    private func fireMissHaptic() {
        guard hapticsEnabled else { return }
        ensureHapticsWarm()
        missHaptic.impactOccurred(intensity: 1.0)
        missHaptic.prepare()
    }

    private func fireRigidHaptic() {
        guard hapticsEnabled else { return }
        ensureHapticsWarm()
        rigidHaptic.impactOccurred()
        rigidHaptic.prepare()
    }

    private func fireSelectionHaptic() {
        guard hapticsEnabled else { return }
        ensureHapticsWarm()
        selectionHaptic.selectionChanged()
        selectionHaptic.prepare()
    }

    private func loadDictionaryPrefs() {
        let ud = UserDefaults.standard
        userLearnedWords = ud.stringArray(forKey: "crisp_userLearnedWords") ?? []
        blockedWords = Set(ud.stringArray(forKey: "crisp_blockedWords") ?? [])
        neverAskWords = Set(ud.stringArray(forKey: "crisp_neverAskWords") ?? [])
        featEllipticalEnabled = ud.object(forKey: "crisp_feat_elliptical") as? Bool ?? true
        featDynamicTargetsEnabled = ud.object(forKey: "crisp_feat_dynamic_targets") as? Bool ?? true
        featRetroBeamEnabled = ud.object(forKey: "crisp_feat_retroactive_beam") as? Bool ?? true
        engine.setResearchFlags(
            elliptical: featEllipticalEnabled,
            dynamicTargets: featDynamicTargetsEnabled,
            retroactiveBeam: featRetroBeamEnabled
        )
        labEllipticalSwitch.isOn = featEllipticalEnabled
        labDynamicTargetsSwitch.isOn = featDynamicTargetsEnabled
        labRetroBeamSwitch.isOn = featRetroBeamEnabled
        if !dictPrefsLoaded {
            dictPrefsLoaded = true
            for w in userLearnedWords {
                engine.learnWord(w)
            }
            for w in blockedWords {
                engine.removeWord(w)
            }
        }
    }

    private func saveDictionaryPrefs() {
        let ud = UserDefaults.standard
        ud.set(userLearnedWords, forKey: "crisp_userLearnedWords")
        ud.set(Array(blockedWords), forKey: "crisp_blockedWords")
        ud.set(Array(neverAskWords), forKey: "crisp_neverAskWords")
    }

    // MARK: - Privacy-Safe Key & Word Miss Telemetry

    private var isSensitiveField: Bool {
        if textDocumentProxy.isSecureTextEntry == true { return true }
        if let ct = textDocumentProxy.textContentType {
            switch ct {
            case .password, .newPassword, .oneTimeCode, .creditCardNumber:
                return true
            default:
                if #available(iOS 17.0, *) {
                    if ct == .creditCardSecurityCode || ct == .creditCardExpiration ||
                       ct == .creditCardExpirationMonth || ct == .creditCardExpirationYear ||
                       ct == .creditCardName || ct == .creditCardType {
                        return true
                    }
                }
            }
        }
        return false
    }

    private func loadTelemetryQueue() {
        if let saved = UserDefaults.standard.array(forKey: "crisp_telemetry_queue") as? [[String: Any]] {
            telemetryQueue = Array(saved.suffix(600))
        }
    }

    private func saveTelemetryQueue() {
        let capped = Array(telemetryQueue.suffix(600))
        telemetryQueue = capped
        UserDefaults.standard.set(capped, forKey: "crisp_telemetry_queue")
    }

    private func enqueueTelemetry(_ event: [String: Any]) {
        guard !isSensitiveField else { return }
        telemetryQueue.append(event)
        if telemetryQueue.count > 600 {
            telemetryQueue.removeFirst(telemetryQueue.count - 600)
        }
        scheduleLiveTelemetryFlush()
    }

    private func scheduleLiveTelemetryFlush() {
        let now = ProcessInfo.processInfo.systemUptime
        if now < telemetryBackoffUntil { return }
        telemetryDebounceTimer?.invalidate()
        telemetryDebounceTimer = Timer.scheduledTimer(withTimeInterval: 0.14, repeats: false) { [weak self] _ in
            self?.flushTelemetryIfNeeded(force: true)
        }
    }

    private func extractLastWord(from text: String) -> String {
        let tokens = text.split { !($0.isLetter || $0 == "'") }
        guard let last = tokens.last else { return "" }
        let s = String(last).lowercased()
        return s.count <= 24 ? s : ""
    }

    private func flushTelemetryIfNeeded(force: Bool) {
        guard !telemetryFlushing, !telemetryQueue.isEmpty else { return }
        let now = ProcessInfo.processInfo.systemUptime
        if !force {
            guard now >= telemetryBackoffUntil, telemetryQueue.count >= 25, (now - lastTelemetryFlushUptime) >= 20.0 else { return }
        } else if now < telemetryBackoffUntil {
            return
        }
        let batch = Array(telemetryQueue.prefix(200))
        guard let body = try? JSONSerialization.data(withJSONObject: ["events": batch]) else { return }

        telemetryFlushing = true
        lastTelemetryFlushUptime = now
        var req = URLRequest(url: Self.telemetryEndpoint)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.timeoutInterval = 3.5
        req.httpBody = body

        let batchCount = batch.count
        URLSession.shared.dataTask(with: req) { [weak self] _, resp, err in
            DispatchQueue.main.async {
                guard let self = self else { return }
                self.telemetryFlushing = false
                if err == nil, let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) {
                    self.telemetryBackoffUntil = 0
                    let dropN = min(batchCount, self.telemetryQueue.count)
                    if dropN > 0 {
                        self.telemetryQueue.removeFirst(dropN)
                        self.saveTelemetryQueue()
                    }
                    if !self.telemetryQueue.isEmpty {
                        self.scheduleLiveTelemetryFlush()
                    }
                } else {
                    self.telemetryBackoffUntil = ProcessInfo.processInfo.systemUptime + 30.0
                    self.saveTelemetryQueue()
                }
            }
        }.resume()
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        persistLearnedModels()
        saveTelemetryQueue()
        flushTelemetryIfNeeded(force: true)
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
            // Exact iOS 27 portrait keyboard height:
            // Pro Max (width >= 420pt): 256pt -> glass top 609pt, 4x45pt keys (661..874pt)
            // Standard Pro (width < 420pt): 248pt -> 4x43pt keys
            let isProMax = UIScreen.main.bounds.width >= 420
            let base: CGFloat = isProMax ? 258 : 250
            target = showNumberRowPref ? (base + 44) : base
        }
        heightConstraint?.constant = target
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        updateThemeAppearance()
        // Ignore textDidChange echoes triggered by our own insertText/deleteBackward calls;
        // otherwise syncContext wipes active_raw/active_taps/candidates after every keystroke!
        if ProcessInfo.processInfo.systemUptime - lastSelfMutationUptime < 0.25 {
            return
        }
        lastEngineActiveWord = ""
        engine.syncContext(textDocumentProxy.documentContextBeforeInput)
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
        view.clipsToBounds = false
        view.isMultipleTouchEnabled = true
        let isProMax = UIScreen.main.bounds.width >= 420
        let baseH: CGFloat = isProMax ? 258 : 250
        let totalHeight: CGFloat = showNumberRow ? (baseH + 44) : baseH
        let hc = view.heightAnchor.constraint(equalToConstant: totalHeight)
        hc.priority = UILayoutPriority(999)
        hc.isActive = true
        self.heightConstraint = hc

        candidateBar.axis = .horizontal
        candidateBar.distribution = .fill
        candidateBar.alignment = .center
        candidateBar.spacing = 0
        candidateBar.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(candidateBar)

        let chipsStack = UIStackView()
        chipsStack.axis = .horizontal
        chipsStack.distribution = .fillEqually
        chipsStack.spacing = 0
        for idx in 0..<3 {
            let btn = UIButton(type: .system)
            btn.tag = idx
            btn.titleLabel?.font = .systemFont(ofSize: 17, weight: .regular)
            btn.titleLabel?.lineBreakMode = .byTruncatingTail
            btn.layer.cornerRadius = 10
            btn.layer.cornerCurve = .continuous
            btn.addTarget(self, action: #selector(onCandidateTapped(_:)), for: .touchUpInside)
            if idx == 0 {
                let lp = UILongPressGestureRecognizer(target: self, action: #selector(onLiteralLongPressed(_:)))
                lp.minimumPressDuration = 0.35
                btn.addGestureRecognizer(lp)
            }
            candidateButtons.append(btn)
            chipsStack.addArrangedSubview(btn)

            if idx < 2 {
                let div = UIView()
                div.translatesAutoresizingMaskIntoConstraints = false
                div.isUserInteractionEnabled = false
                btn.addSubview(div)
                NSLayoutConstraint.activate([
                    div.trailingAnchor.constraint(equalTo: btn.trailingAnchor),
                    div.centerYAnchor.constraint(equalTo: btn.centerYAnchor),
                    div.widthAnchor.constraint(equalToConstant: 0.5),
                    div.heightAnchor.constraint(equalToConstant: 22),
                ])
                candidateDividers.append(div)
            }
        }
        candidateBar.addArrangedSubview(chipsStack)

        // Float diagnostics toggle in the top-right corner outside candidateBar so the 3 columns stay 100% centered
        diagToggleButton.setImage(
            UIImage(systemName: "scope", withConfiguration: UIImage.SymbolConfiguration(pointSize: 12, weight: .medium)),
            for: .normal
        )
        diagToggleButton.translatesAutoresizingMaskIntoConstraints = false
        diagToggleButton.addTarget(self, action: #selector(toggleDiagnostics), for: .touchUpInside)
        view.addSubview(diagToggleButton)

        diagLabel.font = .monospacedSystemFont(ofSize: 10.5, weight: .medium)
        diagLabel.textAlignment = .center
        diagLabel.text = "Tap diagnostics ON · green=key · orange=gap"
        diagLabel.isHidden = !diagnosticsEnabled
        diagLabel.isUserInteractionEnabled = false
        diagLabel.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(diagLabel)

        setupQuickToolsBar()
        setupLearnPromptBar()

        keyCanvas.translatesAutoresizingMaskIntoConstraints = false
        keyCanvas.delegate = self
        keyCanvas.showTapDots = diagnosticsEnabled
        view.addSubview(keyCanvas)

        setupPaletteDrawer()
        setupDictReviewDrawer()

        NSLayoutConstraint.activate([
            // Keep strictly inside view.bounds with tight 32pt height
            candidateBar.topAnchor.constraint(equalTo: view.topAnchor, constant: 0),
            candidateBar.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 6),
            candidateBar.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -6),
            candidateBar.heightAnchor.constraint(equalToConstant: 32),

            diagToggleButton.topAnchor.constraint(equalTo: view.topAnchor, constant: 6),
            diagToggleButton.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -4),
            diagToggleButton.widthAnchor.constraint(equalToConstant: 24),
            diagToggleButton.heightAnchor.constraint(equalToConstant: 24),

            diagLabel.topAnchor.constraint(equalTo: candidateBar.bottomAnchor, constant: -1),
            diagLabel.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 8),
            diagLabel.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -8),
            diagLabel.heightAnchor.constraint(equalToConstant: 12),

            // Strictly inside view.bounds with ZERO gap above Row 1 and ZERO overflow past view.bottom
            keyCanvas.topAnchor.constraint(equalTo: candidateBar.bottomAnchor, constant: 0),
            keyCanvas.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            keyCanvas.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            keyCanvas.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: 0),

            paletteDrawer.topAnchor.constraint(equalTo: candidateBar.bottomAnchor, constant: 2),
            paletteDrawer.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            paletteDrawer.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            paletteDrawer.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: 0),

            dictReviewDrawer.topAnchor.constraint(equalTo: candidateBar.bottomAnchor, constant: 0),
            dictReviewDrawer.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            dictReviewDrawer.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            dictReviewDrawer.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: 0),
        ])
        view.bringSubviewToFront(diagLabel)
        view.bringSubviewToFront(diagToggleButton)
        view.bringSubviewToFront(learnPromptBar)
    }

    private func setupLearnPromptBar() {
        learnPromptBar.isHidden = true
        learnPromptBar.layer.cornerRadius = 15
        learnPromptBar.layer.cornerCurve = .continuous
        learnPromptBar.layer.borderWidth = 0.5
        learnPromptBar.layer.shadowColor = UIColor.black.cgColor
        learnPromptBar.layer.shadowOpacity = 0.22
        learnPromptBar.layer.shadowRadius = 8
        learnPromptBar.layer.shadowOffset = CGSize(width: 0, height: 2)
        learnPromptBar.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(learnPromptBar)

        let blur = UIVisualEffectView(effect: UIBlurEffect(style: .systemChromeMaterial))
        blur.layer.cornerRadius = 15
        blur.layer.cornerCurve = .continuous
        blur.clipsToBounds = true
        blur.translatesAutoresizingMaskIntoConstraints = false
        learnPromptBar.addSubview(blur)

        let stack = UIStackView()
        stack.axis = .horizontal
        stack.alignment = .center
        stack.spacing = 6
        stack.translatesAutoresizingMaskIntoConstraints = false
        learnPromptBar.addSubview(stack)

        let iconView = UIImageView(
            image: UIImage(
                systemName: "text.badge.plus",
                withConfiguration: UIImage.SymbolConfiguration(pointSize: 13, weight: .semibold)
            )
        )
        iconView.tintColor = .systemBlue
        iconView.setContentHuggingPriority(.required, for: .horizontal)
        iconView.setContentCompressionResistancePriority(.required, for: .horizontal)
        stack.addArrangedSubview(iconView)

        learnPromptLabel.lineBreakMode = .byTruncatingTail
        learnPromptLabel.setContentHuggingPriority(.defaultLow, for: .horizontal)
        learnPromptLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        stack.addArrangedSubview(learnPromptLabel)

        var addCfg = UIButton.Configuration.filled()
        addCfg.title = "Add"
        addCfg.cornerStyle = .capsule
        addCfg.baseBackgroundColor = UIColor.systemBlue
        addCfg.baseForegroundColor = .white
        addCfg.contentInsets = NSDirectionalEdgeInsets(top: 3, leading: 11, bottom: 3, trailing: 11)
        addCfg.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { incoming in
            var out = incoming
            out.font = .systemFont(ofSize: 12.5, weight: .semibold)
            return out
        }
        let addBtn = UIButton(configuration: addCfg, primaryAction: UIAction { [weak self] _ in
            self?.confirmLearnPendingWord()
        })
        addBtn.setContentHuggingPriority(.required, for: .horizontal)
        addBtn.setContentCompressionResistancePriority(.required, for: .horizontal)
        stack.addArrangedSubview(addBtn)

        var closeCfg = UIButton.Configuration.plain()
        closeCfg.image = UIImage(
            systemName: "xmark",
            withConfiguration: UIImage.SymbolConfiguration(pointSize: 10.5, weight: .bold)
        )
        closeCfg.baseForegroundColor = UIColor.secondaryLabel
        closeCfg.contentInsets = NSDirectionalEdgeInsets(top: 4, leading: 4, bottom: 4, trailing: 4)
        let closeBtn = UIButton(configuration: closeCfg, primaryAction: UIAction { [weak self] _ in
            self?.hideLearnPromptBar()
        })
        closeBtn.setContentHuggingPriority(.required, for: .horizontal)
        closeBtn.setContentCompressionResistancePriority(.required, for: .horizontal)
        stack.addArrangedSubview(closeBtn)

        NSLayoutConstraint.activate([
            learnPromptBar.topAnchor.constraint(equalTo: view.topAnchor, constant: 1),
            learnPromptBar.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 8),
            learnPromptBar.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -8),
            learnPromptBar.heightAnchor.constraint(equalToConstant: 30),

            blur.topAnchor.constraint(equalTo: learnPromptBar.topAnchor),
            blur.bottomAnchor.constraint(equalTo: learnPromptBar.bottomAnchor),
            blur.leadingAnchor.constraint(equalTo: learnPromptBar.leadingAnchor),
            blur.trailingAnchor.constraint(equalTo: learnPromptBar.trailingAnchor),

            stack.topAnchor.constraint(equalTo: learnPromptBar.topAnchor, constant: 2),
            stack.bottomAnchor.constraint(equalTo: learnPromptBar.bottomAnchor, constant: -2),
            stack.leadingAnchor.constraint(equalTo: learnPromptBar.leadingAnchor, constant: 10),
            stack.trailingAnchor.constraint(equalTo: learnPromptBar.trailingAnchor, constant: -6),
        ])
    }

    @objc private func onLiteralLongPressed(_ gr: UILongPressGestureRecognizer) {
        guard gr.state == .began else { return }
        let rawTitle = candidateButtons.first?.title(for: .normal) ?? ""
        let trimmed = rawTitle.trimmingCharacters(in: CharacterSet(charactersIn: "“”\"' "))
        let word = trimmed.isEmpty ? lastEngineActiveWord.trimmingCharacters(in: .whitespacesAndNewlines) : trimmed
        guard !word.isEmpty else { return }
        let low = word.lowercased()
        guard !neverAskWords.contains(low) else { return }
        if userLearnedWords.contains(where: { $0.caseInsensitiveCompare(word) == .orderedSame }) {
            return
        }
        fireRigidHaptic()
        pendingLearnWord = word
        let isLight = resolvedTheme() == .light
        learnPromptBar.backgroundColor = isLight
            ? UIColor(white: 1.0, alpha: 0.72)
            : UIColor(white: 0.14, alpha: 0.78)
        learnPromptBar.layer.borderColor = isLight
            ? UIColor(white: 0.0, alpha: 0.08).cgColor
            : UIColor(white: 1.0, alpha: 0.14).cgColor

        let attr = NSMutableAttributedString(
            string: "Add ",
            attributes: [
                .font: UIFont.systemFont(ofSize: 13, weight: .regular),
                .foregroundColor: isLight ? UIColor(white: 0, alpha: 0.55) : UIColor(white: 1, alpha: 0.62),
            ]
        )
        attr.append(NSAttributedString(
            string: "“\(word)”",
            attributes: [
                .font: UIFont.systemFont(ofSize: 13.5, weight: .semibold),
                .foregroundColor: isLight ? UIColor.black : UIColor.white,
            ]
        ))
        learnPromptLabel.attributedText = attr
        diagToggleButton.isHidden = true
        learnPromptBar.alpha = 0
        learnPromptBar.transform = CGAffineTransform(scaleX: 0.96, y: 0.96)
        learnPromptBar.isHidden = false
        UIView.animate(withDuration: 0.16, delay: 0, options: [.curveEaseOut]) {
            self.learnPromptBar.alpha = 1
            self.learnPromptBar.transform = .identity
        }
    }

    private func confirmLearnPendingWord() {
        guard let word = pendingLearnWord else { return }
        fireSelectionHaptic()
        engine.learnWord(word)
        let low = word.lowercased()
        blockedWords.remove(low)
        if !userLearnedWords.contains(where: { $0.caseInsensitiveCompare(word) == .orderedSame }) {
            userLearnedWords.insert(word, at: 0)
        }
        saveDictionaryPrefs()
        hideLearnPromptBar()
    }

    private func neverAskPendingWord() {
        guard let word = pendingLearnWord else { return }
        fireSelectionHaptic()
        neverAskWords.insert(word.lowercased())
        saveDictionaryPrefs()
        hideLearnPromptBar()
    }

    private func hideLearnPromptBar() {
        pendingLearnWord = nil
        learnPromptBar.isHidden = true
        diagToggleButton.isHidden = false
    }

    // MARK: - Tinder-Style Dictionary Review Deck (Symbols Mode `📖`)

    private func setupDictReviewDrawer() {
        dictReviewDrawer.isHidden = true
        dictReviewDrawer.backgroundColor = .clear
        dictReviewDrawer.clipsToBounds = true
        dictReviewDrawer.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(dictReviewDrawer)

        let topBar = UIStackView()
        topBar.axis = .horizontal
        topBar.alignment = .center
        topBar.distribution = .equalSpacing
        topBar.translatesAutoresizingMaskIntoConstraints = false
        dictReviewDrawer.addSubview(topBar)

        dictModeSeg.selectedSegmentIndex = 0
        dictModeSeg.addAction(UIAction { [weak self] _ in
            self?.fireSelectionHaptic()
            self?.updateDictDrawerTab()
        }, for: .valueChanged)
        topBar.addArrangedSubview(dictModeSeg)

        dictCountLabel.font = .monospacedDigitSystemFont(ofSize: 12.5, weight: .medium)
        dictCountLabel.textAlignment = .center
        topBar.addArrangedSubview(dictCountLabel)

        let doneBtn = UIButton(type: .system)
        doneBtn.setTitle("Done", for: .normal)
        doneBtn.titleLabel?.font = .systemFont(ofSize: 14, weight: .semibold)
        doneBtn.addAction(UIAction { [weak self] _ in
            self?.closeDictReviewDrawer()
        }, for: .touchUpInside)
        topBar.addArrangedSubview(doneBtn)

        // Research Lab toggle panel (visible when "Lab" tab selected)
        labPanelView.axis = .vertical
        labPanelView.spacing = 10
        labPanelView.isHidden = true
        labPanelView.translatesAutoresizingMaskIntoConstraints = false
        dictReviewDrawer.addSubview(labPanelView)

        let labItems: [(String, String, UISwitch, () -> Void)] = [
            ("Elliptical Touch Model", "Posture + travel-direction covariance", labEllipticalSwitch, { [weak self] in
                guard let self = self else { return }
                self.featEllipticalEnabled = self.labEllipticalSwitch.isOn
                self.applyResearchFlags()
            }),
            ("Invisible Target Resizing", "Anchored next-letter gap expansion", labDynamicTargetsSwitch, { [weak self] in
                guard let self = self else { return }
                self.featDynamicTargetsEnabled = self.labDynamicTargetsSwitch.isOn
                self.applyResearchFlags()
            }),
            ("2-Word Context Beam", "Retroactive we're / it's / you're / than", labRetroBeamSwitch, { [weak self] in
                guard let self = self else { return }
                self.featRetroBeamEnabled = self.labRetroBeamSwitch.isOn
                self.applyResearchFlags()
            }),
        ]
        labRowLabels.removeAll()
        for (title, sub, sw, handler) in labItems {
            let row = UIStackView()
            row.axis = .horizontal
            row.alignment = .center
            row.spacing = 8

            let txtStack = UIStackView()
            txtStack.axis = .vertical
            txtStack.spacing = 1

            let tLbl = UILabel()
            tLbl.text = title
            tLbl.font = .systemFont(ofSize: 14, weight: .semibold)
            labRowLabels.append(tLbl)
            txtStack.addArrangedSubview(tLbl)

            let sLbl = UILabel()
            sLbl.text = sub
            sLbl.font = .systemFont(ofSize: 11.5, weight: .regular)
            sLbl.textColor = .secondaryLabel
            txtStack.addArrangedSubview(sLbl)

            sw.isOn = true
            sw.transform = CGAffineTransform(scaleX: 0.85, y: 0.85)
            sw.addAction(UIAction { _ in handler() }, for: .valueChanged)

            row.addArrangedSubview(txtStack)
            row.addArrangedSubview(sw)
            labPanelView.addArrangedSubview(row)
        }

        dictCardView.layer.cornerRadius = 16
        dictCardView.layer.cornerCurve = .continuous
        dictCardView.layer.shadowColor = UIColor.black.cgColor
        dictCardView.layer.shadowOpacity = 0.22
        dictCardView.layer.shadowRadius = 8
        dictCardView.layer.shadowOffset = CGSize(width: 0, height: 3)
        dictCardView.translatesAutoresizingMaskIntoConstraints = false
        dictReviewDrawer.addSubview(dictCardView)

        let pan = UIPanGestureRecognizer(target: self, action: #selector(onDictCardPanned(_:)))
        dictCardView.addGestureRecognizer(pan)

        dictCardWordLabel.font = .systemFont(ofSize: 28, weight: .semibold)
        dictCardWordLabel.textAlignment = .center
        dictCardWordLabel.adjustsFontSizeToFitWidth = true
        dictCardWordLabel.minimumScaleFactor = 0.6
        dictCardWordLabel.translatesAutoresizingMaskIntoConstraints = false
        dictCardView.addSubview(dictCardWordLabel)

        dictCardBadgeLabel.font = .systemFont(ofSize: 11.5, weight: .medium)
        dictCardBadgeLabel.textAlignment = .center
        dictCardBadgeLabel.translatesAutoresizingMaskIntoConstraints = false
        dictCardView.addSubview(dictCardBadgeLabel)

        dictCardStampLabel.font = .systemFont(ofSize: 13, weight: .heavy)
        dictCardStampLabel.textAlignment = .center
        dictCardStampLabel.layer.cornerRadius = 6
        dictCardStampLabel.layer.borderWidth = 1.5
        dictCardStampLabel.alpha = 0
        dictCardStampLabel.translatesAutoresizingMaskIntoConstraints = false
        dictCardView.addSubview(dictCardStampLabel)

        dictEmptyLabel.font = .systemFont(ofSize: 14, weight: .medium)
        dictEmptyLabel.textAlignment = .center
        dictEmptyLabel.numberOfLines = 2
        dictEmptyLabel.isHidden = true
        dictEmptyLabel.translatesAutoresizingMaskIntoConstraints = false
        dictReviewDrawer.addSubview(dictEmptyLabel)

        let actionsBar = UIStackView()
        actionsBar.axis = .horizontal
        actionsBar.distribution = .fillEqually
        actionsBar.spacing = 8
        actionsBar.translatesAutoresizingMaskIntoConstraints = false
        dictReviewDrawer.addSubview(actionsBar)

        let removeBtn = UIButton(type: .system)
        removeBtn.setTitle("✕ Remove", for: .normal)
        removeBtn.titleLabel?.font = .systemFont(ofSize: 14, weight: .semibold)
        removeBtn.setTitleColor(.systemRed, for: .normal)
        removeBtn.backgroundColor = UIColor.systemRed.withAlphaComponent(0.15)
        removeBtn.layer.cornerRadius = 10
        removeBtn.addAction(UIAction { [weak self] _ in self?.animateDictDecision(.remove) }, for: .touchUpInside)
        actionsBar.addArrangedSubview(removeBtn)

        let neverBtn = UIButton(type: .system)
        neverBtn.setTitle("Never Ask", for: .normal)
        neverBtn.titleLabel?.font = .systemFont(ofSize: 13.5, weight: .semibold)
        neverBtn.setTitleColor(.systemOrange, for: .normal)
        neverBtn.backgroundColor = UIColor.systemOrange.withAlphaComponent(0.15)
        neverBtn.layer.cornerRadius = 10
        neverBtn.addAction(UIAction { [weak self] _ in self?.animateDictDecision(.neverAsk) }, for: .touchUpInside)
        actionsBar.addArrangedSubview(neverBtn)

        let keepBtn = UIButton(type: .system)
        keepBtn.setTitle("✓ Keep", for: .normal)
        keepBtn.titleLabel?.font = .systemFont(ofSize: 14, weight: .semibold)
        keepBtn.setTitleColor(.systemGreen, for: .normal)
        keepBtn.backgroundColor = UIColor.systemGreen.withAlphaComponent(0.15)
        keepBtn.layer.cornerRadius = 10
        keepBtn.addAction(UIAction { [weak self] _ in self?.animateDictDecision(.keep) }, for: .touchUpInside)
        actionsBar.addArrangedSubview(keepBtn)

        NSLayoutConstraint.activate([
            topBar.topAnchor.constraint(equalTo: dictReviewDrawer.topAnchor, constant: 4),
            topBar.leadingAnchor.constraint(equalTo: dictReviewDrawer.leadingAnchor, constant: 12),
            topBar.trailingAnchor.constraint(equalTo: dictReviewDrawer.trailingAnchor, constant: -12),
            topBar.heightAnchor.constraint(equalToConstant: 28),

            dictCardView.topAnchor.constraint(equalTo: topBar.bottomAnchor, constant: 8),
            dictCardView.leadingAnchor.constraint(equalTo: dictReviewDrawer.leadingAnchor, constant: 24),
            dictCardView.trailingAnchor.constraint(equalTo: dictReviewDrawer.trailingAnchor, constant: -24),
            dictCardView.bottomAnchor.constraint(equalTo: actionsBar.topAnchor, constant: -10),

            dictCardWordLabel.centerXAnchor.constraint(equalTo: dictCardView.centerXAnchor),
            dictCardWordLabel.centerYAnchor.constraint(equalTo: dictCardView.centerYAnchor, constant: -8),
            dictCardWordLabel.leadingAnchor.constraint(equalTo: dictCardView.leadingAnchor, constant: 16),
            dictCardWordLabel.trailingAnchor.constraint(equalTo: dictCardView.trailingAnchor, constant: -16),

            dictCardBadgeLabel.topAnchor.constraint(equalTo: dictCardWordLabel.bottomAnchor, constant: 4),
            dictCardBadgeLabel.centerXAnchor.constraint(equalTo: dictCardView.centerXAnchor),

            dictCardStampLabel.topAnchor.constraint(equalTo: dictCardView.topAnchor, constant: 8),
            dictCardStampLabel.centerXAnchor.constraint(equalTo: dictCardView.centerXAnchor),
            dictCardStampLabel.widthAnchor.constraint(greaterThanOrEqualToConstant: 76),
            dictCardStampLabel.heightAnchor.constraint(equalToConstant: 22),

            dictEmptyLabel.centerXAnchor.constraint(equalTo: dictCardView.centerXAnchor),
            dictEmptyLabel.centerYAnchor.constraint(equalTo: dictCardView.centerYAnchor),
            dictEmptyLabel.leadingAnchor.constraint(equalTo: dictReviewDrawer.leadingAnchor, constant: 24),
            dictEmptyLabel.trailingAnchor.constraint(equalTo: dictReviewDrawer.trailingAnchor, constant: -24),

            actionsBar.leadingAnchor.constraint(equalTo: dictReviewDrawer.leadingAnchor, constant: 12),
            actionsBar.trailingAnchor.constraint(equalTo: dictReviewDrawer.trailingAnchor, constant: -12),
            actionsBar.bottomAnchor.constraint(equalTo: dictReviewDrawer.bottomAnchor, constant: -6),
            actionsBar.heightAnchor.constraint(equalToConstant: 36),

            labPanelView.topAnchor.constraint(equalTo: topBar.bottomAnchor, constant: 12),
            labPanelView.leadingAnchor.constraint(equalTo: dictReviewDrawer.leadingAnchor, constant: 16),
            labPanelView.trailingAnchor.constraint(equalTo: dictReviewDrawer.trailingAnchor, constant: -16),
        ])
    }

    private func applyResearchFlags() {
        fireSelectionHaptic()
        let ud = UserDefaults.standard
        ud.set(featEllipticalEnabled, forKey: "crisp_feat_elliptical")
        ud.set(featDynamicTargetsEnabled, forKey: "crisp_feat_dynamic_targets")
        ud.set(featRetroBeamEnabled, forKey: "crisp_feat_retroactive_beam")
        engine.setResearchFlags(
            elliptical: featEllipticalEnabled,
            dynamicTargets: featDynamicTargetsEnabled,
            retroactiveBeam: featRetroBeamEnabled
        )
    }

    private func updateDictDrawerTab() {
        let isLab = (dictModeSeg.selectedSegmentIndex == 1)
        let isLight = resolvedTheme() == .light
        for lbl in labRowLabels {
            lbl.textColor = isLight ? .black : .white
        }
        labPanelView.isHidden = !isLab
        dictCountLabel.isHidden = isLab
        for sub in dictReviewDrawer.subviews where sub !== labPanelView && sub !== dictReviewDrawer.subviews.first {
            if sub === dictCardView || sub === dictEmptyLabel {
                // handled below
            } else {
                sub.isHidden = isLab
            }
        }
        if isLab {
            dictCardView.isHidden = true
            dictEmptyLabel.isHidden = true
        } else {
            renderCurrentDictCard()
        }
    }

    private enum DictSwipeDecision {
        case remove
        case keep
        case neverAsk
    }

    private func openDictReviewDrawer() {
        hideLearnPromptBar()
        paletteDrawer.isHidden = true
        keyCanvas.isHidden = true
        dictReviewDrawer.isHidden = false
        reloadDictDeck()
        updateDictDrawerTab()
    }

    private func closeDictReviewDrawer() {
        fireSelectionHaptic()
        dictReviewDrawer.isHidden = true
        keyCanvas.isHidden = false
    }

    private func reloadDictDeck() {
        dictDeckWords.removeAll()
        dictDeckIndex = 0
        var seen = Set<String>()

        for w in userLearnedWords {
            let low = w.lowercased()
            if !neverAskWords.contains(low) && !blockedWords.contains(low) && seen.insert(low).inserted {
                dictDeckWords.append(w)
            }
        }
        renderCurrentDictCard()
    }

    private func renderCurrentDictCard() {
        let isLight = resolvedTheme() == .light
        dictScopeButton.setTitle("My Words", for: .normal)
        dictScopeButton.backgroundColor = .clear
        dictScopeButton.setTitleColor(isLight ? .black : .white, for: .normal)
        dictCountLabel.textColor = isLight ? UIColor(white: 0.0, alpha: 0.55) : UIColor(white: 1.0, alpha: 0.6)
        dictCardView.backgroundColor = isLight ? .white : UIColor(white: 0.22, alpha: 1.0)
        dictCardWordLabel.textColor = isLight ? .black : .white
        dictCardBadgeLabel.textColor = isLight ? UIColor(white: 0.0, alpha: 0.5) : UIColor(white: 1.0, alpha: 0.55)
        dictEmptyLabel.textColor = isLight ? UIColor(white: 0.0, alpha: 0.6) : UIColor(white: 1.0, alpha: 0.65)

        dictCardView.transform = .identity
        dictCardView.alpha = 1
        dictCardStampLabel.alpha = 0

        guard dictDeckIndex < dictDeckWords.count else {
            dictCardView.isHidden = true
            dictEmptyLabel.isHidden = false
            dictEmptyLabel.text = "No added words to review.\nLong-press a “word” to add it."
            dictCountLabel.text = "0 / 0"
            return
        }

        let word = dictDeckWords[dictDeckIndex]
        dictCardView.isHidden = false
        dictEmptyLabel.isHidden = true
        dictCardWordLabel.text = word
        dictCardBadgeLabel.text = "swipe ← remove · → keep"
        dictCountLabel.text = "\(dictDeckIndex + 1) / \(dictDeckWords.count)"
    }

    @objc private func onDictCardPanned(_ gr: UIPanGestureRecognizer) {
        let tx = gr.translation(in: dictReviewDrawer).x
        switch gr.state {
        case .changed:
            let angle = (tx / 420.0) * 0.28
            dictCardView.transform = CGAffineTransform(translationX: tx, y: 0).rotated(by: angle)
            let progress = min(1.0, abs(tx) / 65.0)
            dictCardStampLabel.alpha = progress
            if tx < -8 {
                dictCardStampLabel.text = " REMOVE "
                dictCardStampLabel.textColor = .systemRed
                dictCardStampLabel.layer.borderColor = UIColor.systemRed.cgColor
            } else if tx > 8 {
                dictCardStampLabel.text = " KEEP "
                dictCardStampLabel.textColor = .systemGreen
                dictCardStampLabel.layer.borderColor = UIColor.systemGreen.cgColor
            } else {
                dictCardStampLabel.alpha = 0
            }
        case .ended, .cancelled:
            let vx = gr.velocity(in: dictReviewDrawer).x
            if tx < -65 || vx < -450 {
                animateDictDecision(.remove)
            } else if tx > 65 || vx > 450 {
                animateDictDecision(.keep)
            } else {
                UIView.animate(withDuration: 0.22, delay: 0, usingSpringWithDamping: 0.72, initialSpringVelocity: 0.5) {
                    self.dictCardView.transform = .identity
                    self.dictCardStampLabel.alpha = 0
                }
            }
        default:
            break
        }
    }

    private func animateDictDecision(_ decision: DictSwipeDecision) {
        guard dictDeckIndex < dictDeckWords.count else { return }
        let word = dictDeckWords[dictDeckIndex]
        let low = word.lowercased()

        switch decision {
        case .remove:
            fireMissHaptic()
            engine.removeWord(word)
            userLearnedWords.removeAll { $0.caseInsensitiveCompare(word) == .orderedSame }
            blockedWords.insert(low)
            saveDictionaryPrefs()
        case .neverAsk:
            fireSelectionHaptic()
            neverAskWords.insert(low)
            saveDictionaryPrefs()
        case .keep:
            fireTapHaptic(intensity: 0.65)
        }

        let targetTransform: CGAffineTransform
        switch decision {
        case .remove:
            targetTransform = CGAffineTransform(translationX: -view.bounds.width, y: 12).rotated(by: -0.25)
        case .keep:
            targetTransform = CGAffineTransform(translationX: view.bounds.width, y: 12).rotated(by: 0.25)
        case .neverAsk:
            targetTransform = CGAffineTransform(translationX: 0, y: -60).scaledBy(x: 0.85, y: 0.85)
        }

        UIView.animate(withDuration: 0.18, animations: {
            self.dictCardView.transform = targetTransform
            self.dictCardView.alpha = 0
        }, completion: { _ in
            self.dictDeckIndex += 1
            self.renderCurrentDictCard()
        })
    }

    private func setupQuickToolsBar() {
        quickToolsBar.isHidden = true
        quickToolsBar.axis = .horizontal
        quickToolsBar.distribution = .fillEqually
        quickToolsBar.spacing = 4
        quickToolsBar.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(quickToolsBar)

        let actions: [(String, () -> CrispActionPayload?)] = [
            ("↶", { [weak self] in self?.engine.undo() }),
            ("↷", { [weak self] in self?.engine.redo() }),
            ("\"…\"", { [weak self] in self?.engine.wrapPair(open: "\"", close: "\"") }),
            ("(…)", { [weak self] in self?.engine.wrapPair(open: "(", close: ")") }),
            ("`…`", { [weak self] in self?.engine.wrapPair(open: "`", close: "`") }),
            ("✕", { [weak self] in self?.quickToolsBar.isHidden = true; return nil }),
        ]
        for (title, handler) in actions {
            let b = UIButton(type: .system)
            b.setTitle(title, for: .normal)
            b.titleLabel?.font = .systemFont(ofSize: 15, weight: .semibold)
            b.titleLabel?.adjustsFontSizeToFitWidth = true
            b.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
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

    private static let emojiCategories: [(icon: String, emojis: [String])] = [
        ("face.smiling", [
            "😀","😃","😄","😁","😆","😅","🤣","😂","🙂","🙃","😉","😊","😇","🥰","😍","🤩",
            "😘","😗","😚","😙","🥲","😋","😛","😜","🤪","😝","🤑","🤗","🤭","🤫","🤔","🫡",
            "🤐","🤨","😐","😑","😶","😏","😒","🙄","😬","😮‍💨","🤥","😌","😔","😪","🤤","😴",
            "😷","🤒","🤕","🤢","🤮","🤧","🥵","🥶","🥴","😵","🤯","🤠","🥳","🥸","😎","🤓",
            "🧐","😕","🫤","😟","🙁","😮","😯","😲","😳","🥺","🥹","😦","😧","😨","😰","😥",
            "😢","😭","😱","😖","😣","😞","😓","😩","😫","🥱","😤","😡","😠","🤬","😈","💀",
            "💩","🤡","👻","👽","🤖","🙈","🙉","🙊"
        ]),
        ("hand.wave", [
            "👋","🤚","🖐️","✋","🖖","👌","🤌","🤏","✌️","🤞","🫰","🤟","🤘","🤙","👈","👉",
            "👆","👇","☝️","👍","👎","✊","👊","🤛","🤜","👏","🙌","🫶","👐","🤲","🤝","🙏",
            "✍️","💅","💪","🦵","🦶","👀","🧠","🫀","👤","👥","🫂","🗣️","👶","👧","👦","👩",
            "👨","🧑","👱","🧔","👵","👴","💃","🕺","🏃","🚶","🧘","🤷","🤦","🙋","🙆","🙅"
        ]),
        ("pawprint", [
            "🐶","🐱","🐭","🐹","🐰","🦊","🐻","🐼","🐻‍❄️","🐨","🐯","🦁","🐮","🐷","🐸","🐵",
            "🐔","🐧","🐦","🐤","🦆","🦅","🦉","🦇","🐺","🐗","🐴","🦄","🐝","🦋","🐌","🐞",
            "🐢","🐍","🦎","🦖","🦕","🐙","🦑","🦐","🦞","🦀","🐠","🐟","🐬","🐳","🐋","🦈",
            "🌸","💐","🌹","🌺","🌻","🌼","🌷","🌱","🪴","🌲","🌳","🌴","🌵","🍀","🍁","🍂",
            "🍃","☀️","🌤️","⛅","🌧️","⛈️","🌩️","❄️","🔥","💧","🌊","🌈","⭐","🌟","✨","🌙"
        ]),
        ("fork.knife", [
            "🍏","🍎","🍐","🍊","🍋","🍌","🍉","🍇","🍓","🫐","🍈","🍒","🍑","🥭","🍍","🥥",
            "🥝","🍅","🥑","🥦","🥬","🥒","🌶️","🫑","🌽","🥕","🧄","🧅","🥔","🍠","🥐","🥯",
            "🍞","🥖","🥨","🧀","🥚","🍳","🧈","🥞","🧇","🥓","🥩","🍗","🍖","🌭","🍔","🍟",
            "🍕","🫓","🥪","🌮","🌯","🥗","🍝","🍜","🍲","🍛","🍣","🍱","🥟","🍤","🍙","🍚",
            "🍦","🍧","🍨","🍩","🍪","🎂","🍰","🧁","🥧","🍫","🍬","🍭","☕","🍵","🧋","🥤",
            "🍺","🍻","🥂","🍷","🥃","🍸","🍹","🍾"
        ]),
        ("sportscourt", [
            "⚽","🏀","🏈","⚾","🥎","🎾","🏐","🏉","🥏","🎱","🏓","🏸","🏒","🥍","🏏","⛳",
            "🏹","🎣","🤿","🥊","🥋","🎽","🛹","🛼","🛷","⛸️","🎿","⛷️","🏂","🏋️","🤸","⛹️",
            "🏊","🚴","🏆","🥇","🥈","🥉","🏅","🎖️","🎫","🎟️","🎭","🎨","🎬","🎤","🎧","🎼",
            "🎹","🥁","🎷","🎺","🎸","🎻","🎲","♟️","🎯","🎳","🎮","🕹️","🎰","🧩"
        ]),
        ("car", [
            "🚗","🚕","🚙","🚌","🚎","🏎️","🚓","🚑","🚒","🚐","🛻","🚚","🚛","🚜","🏍️","🛵",
            "🚲","🛴","🚨","🚦","🛑","🚧","⚓","⛵","🚤","🛳️","⛴️","🛥️","✈️","🛫","🛬","🚁",
            "🚀","🛸","🚂","🚆","🚇","🚊","🚉","🏠","🏡","🏢","🏥","🏦","🏨","🏪","🏫","🏰",
            "🗽","🗼","🌉","🌃","🌆","🌇","🌄","🌅","🏜️","🏝️","🏞️","🏟️","🗺️","🧭","🌍","🌎"
        ]),
        ("lightbulb", [
            "⌚","📱","💻","⌨️","🖥️","🖨️","🖱️","💾","💿","📷","📸","📹","🎥","📞","☎️","📺",
            "📻","🎙️","⏰","⏱️","⏳","🔋","🔌","💡","🔦","🕯️","💸","💵","💳","💎","⚖️","🔧",
            "🔨","🛠️","⛏️","🔩","⚙️","🧲","🔫","💣","🧨","🔪","🛡️","💊","🩹","🩺","🧬","🔬",
            "🔭","📡","🎁","🎈","🎉","🎊","🎀","🪅","🛍️","✉️","📩","📨","📦","📫","📝","✏️",
            "🖊️","📌","📍","📎","✂️","📁","📂","📅","📆","📊","📈","📉","📋","📖","📚","🔑",
            "🗝️","🔒","🔓","🔔","🔕","📢","📣"
        ]),
        ("heart", [
            "❤️","🧡","💛","💚","💙","💜","🖤","🤍","🤎","💔","❤️‍🔥","❤️‍🩹","💕","💞","💓","💗",
            "💖","💘","💝","💟","☮️","✝️","☪️","🕉️","☸️","✡️","🔯","☯️","☦️","🛐","⛎","♈",
            "💯","💢","💥","💫","💦","💨","🕳️","💬","💭","💤","✅","☑️","✔️","❌","❎","➕",
            "➖","➗","✖️","♾️","💲","™️","©️","®️","❗","❓","‼️","⁉️","🔴","🟠","🟡","🟢",
            "🔵","🟣","⚫","⚪","🟤","🔺","🔻","🔸","🔹","🔶","🔷","▪️","▫️","◼️","◻️","🎵",
            "🎶","🏳️","🏴","🏁","🚩","🇺🇸"
        ]),
    ]

    private func setupPaletteDrawer() {
        paletteDrawer.isHidden = true
        paletteDrawer.backgroundColor = .clear
        paletteDrawer.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(paletteDrawer)

        paletteGridScroll.showsHorizontalScrollIndicator = false
        paletteGridScroll.showsVerticalScrollIndicator = true
        paletteGridScroll.translatesAutoresizingMaskIntoConstraints = false
        paletteDrawer.addSubview(paletteGridScroll)

        paletteGridStack.axis = .vertical
        paletteGridStack.spacing = 4
        paletteGridStack.translatesAutoresizingMaskIntoConstraints = false
        paletteGridScroll.addSubview(paletteGridStack)

        let bottomBar = UIStackView()
        bottomBar.axis = .horizontal
        bottomBar.distribution = .fill
        bottomBar.alignment = .center
        bottomBar.spacing = 4
        bottomBar.translatesAutoresizingMaskIntoConstraints = false
        paletteDrawer.addSubview(bottomBar)

        let abcBtn = UIButton(type: .system)
        abcBtn.setTitle("ABC", for: .normal)
        abcBtn.titleLabel?.font = .systemFont(ofSize: 15, weight: .medium)
        abcBtn.widthAnchor.constraint(equalToConstant: 44).isActive = true
        abcBtn.addAction(UIAction { [weak self] _ in
            self?.closePaletteDrawer()
        }, for: .touchUpInside)
        bottomBar.addArrangedSubview(abcBtn)

        let catStack = UIStackView()
        catStack.axis = .horizontal
        catStack.distribution = .fillEqually
        catStack.spacing = 0
        let symCfg = UIImage.SymbolConfiguration(pointSize: 16, weight: .regular)
        emojiCategoryButtons.removeAll()
        for (idx, cat) in Self.emojiCategories.enumerated() {
            let b = UIButton(type: .system)
            b.setImage(UIImage(systemName: cat.icon, withConfiguration: symCfg), for: .normal)
            b.tag = idx
            b.addTarget(self, action: #selector(onEmojiCategoryTapped(_:)), for: .touchUpInside)
            emojiCategoryButtons.append(b)
            catStack.addArrangedSubview(b)
        }
        bottomBar.addArrangedSubview(catStack)

        let delBtn = UIButton(type: .system)
        delBtn.setImage(UIImage(systemName: "delete.left", withConfiguration: symCfg), for: .normal)
        delBtn.widthAnchor.constraint(equalToConstant: 44).isActive = true
        delBtn.addAction(UIAction { [weak self] _ in
            guard let self = self else { return }
            if self.hapticsEnabled {
                self.tapHaptic.impactOccurred()
                self.tapHaptic.prepare()
            }
            self.lastSelfMutationUptime = ProcessInfo.processInfo.systemUptime
            self.textDocumentProxy.deleteBackward()
        }, for: .touchUpInside)
        bottomBar.addArrangedSubview(delBtn)

        NSLayoutConstraint.activate([
            paletteGridScroll.topAnchor.constraint(equalTo: paletteDrawer.topAnchor, constant: 2),
            paletteGridScroll.leadingAnchor.constraint(equalTo: paletteDrawer.leadingAnchor, constant: 6),
            paletteGridScroll.trailingAnchor.constraint(equalTo: paletteDrawer.trailingAnchor, constant: -6),
            paletteGridScroll.bottomAnchor.constraint(equalTo: bottomBar.topAnchor, constant: -4),

            paletteGridStack.topAnchor.constraint(equalTo: paletteGridScroll.contentLayoutGuide.topAnchor),
            paletteGridStack.leadingAnchor.constraint(equalTo: paletteGridScroll.frameLayoutGuide.leadingAnchor),
            paletteGridStack.trailingAnchor.constraint(equalTo: paletteGridScroll.frameLayoutGuide.trailingAnchor),
            paletteGridStack.bottomAnchor.constraint(equalTo: paletteGridScroll.contentLayoutGuide.bottomAnchor),

            bottomBar.leadingAnchor.constraint(equalTo: paletteDrawer.leadingAnchor, constant: 6),
            bottomBar.trailingAnchor.constraint(equalTo: paletteDrawer.trailingAnchor, constant: -6),
            bottomBar.bottomAnchor.constraint(equalTo: paletteDrawer.bottomAnchor, constant: -2),
            bottomBar.heightAnchor.constraint(equalToConstant: 36),
        ])
    }

    private func closePaletteDrawer() {
        paletteDrawer.isHidden = true
        keyCanvas.isHidden = false
    }

    @objc private func togglePaletteDrawer() {
        let opening = paletteDrawer.isHidden
        paletteDrawer.isHidden = !opening
        keyCanvas.isHidden = opening
        if opening {
            reloadPaletteItems()
        }
    }

    @objc private func onEmojiCategoryTapped(_ sender: UIButton) {
        if hapticsEnabled {
            selectionHaptic.selectionChanged()
            selectionHaptic.prepare()
        }
        activeEmojiCategoryIndex = sender.tag
        reloadPaletteItems()
    }

    private func reloadPaletteItems() {
        let theme = resolvedTheme()
        let activeTint: UIColor = (theme == .light) ? .black : .white
        let mutedTint: UIColor = (theme == .light) ? UIColor(white: 0.0, alpha: 0.35) : UIColor(white: 1.0, alpha: 0.38)
        paletteDrawer.tintColor = activeTint
        for (idx, btn) in emojiCategoryButtons.enumerated() {
            btn.tintColor = (idx == activeEmojiCategoryIndex) ? activeTint : mutedTint
        }

        paletteGridStack.arrangedSubviews.forEach { $0.removeFromSuperview() }
        paletteGridScroll.setContentOffset(.zero, animated: false)
        let items = Self.emojiCategories[activeEmojiCategoryIndex].emojis
        let cols = 8

        var row = UIStackView()
        row.axis = .horizontal
        row.distribution = .fillEqually
        row.spacing = 2
        for (idx, emoji) in items.enumerated() {
            if idx > 0 && idx % cols == 0 {
                paletteGridStack.addArrangedSubview(row)
                row = UIStackView()
                row.axis = .horizontal
                row.distribution = .fillEqually
                row.spacing = 2
            }
            let btn = UIButton(type: .system)
            btn.setTitle(emoji, for: .normal)
            btn.titleLabel?.font = .systemFont(ofSize: 30)
            btn.heightAnchor.constraint(equalToConstant: 40).isActive = true
            btn.addAction(UIAction { [weak self] _ in
                guard let self = self else { return }
                if self.hapticsEnabled {
                    self.tapHaptic.impactOccurred()
                    self.tapHaptic.prepare()
                }
                self.lastSelfMutationUptime = ProcessInfo.processInfo.systemUptime
                self.textDocumentProxy.insertText(emoji)
            }, for: .touchUpInside)
            row.addArrangedSubview(btn)
        }
        while row.arrangedSubviews.count > 0 && row.arrangedSubviews.count < cols {
            row.addArrangedSubview(UIView())
        }
        if !row.arrangedSubviews.isEmpty {
            paletteGridStack.addArrangedSubview(row)
        }
    }

    private func resolvedTheme() -> CrispTheme {
        if activeTheme != .auto { return activeTheme }
        if textDocumentProxy.keyboardAppearance == .dark { return .dark }
        if textDocumentProxy.keyboardAppearance == .light { return .light }
        return (view.traitCollection.userInterfaceStyle == .dark) ? .dark : .light
    }

    private func updateThemeAppearance() {
        let theme = resolvedTheme()
        let bg: UIColor
        let textCol: UIColor
        let glassCatch = UIColor(white: 0.0, alpha: 0.01)
        switch theme {
        case .oled:
            bg = .black
            textCol = .white
        case .dark:
            bg = (activeTheme == .auto) ? glassCatch : UIColor(red: 0.11, green: 0.11, blue: 0.13, alpha: 1.0)
            textCol = .white
        case .light:
            bg = (activeTheme == .auto) ? glassCatch : UIColor(red: 0.82, green: 0.84, blue: 0.87, alpha: 1.0)
            textCol = .black
        case .cyber:
            bg = UIColor(red: 0.05, green: 0.06, blue: 0.08, alpha: 1.0)
            textCol = UIColor(red: 0.98, green: 0.75, blue: 0.18, alpha: 1.0)
        case .auto:
            bg = glassCatch
            textCol = .label
        }
        view.backgroundColor = bg
        keyCanvas.applyTheme(theme)
        let divColor = (theme == .light)
            ? UIColor(white: 0.0, alpha: 0.14)
            : UIColor(white: 1.0, alpha: 0.15)
        let candColor = (theme == .light)
            ? UIColor(white: 0.0, alpha: 0.78)
            : UIColor(white: 1.0, alpha: 0.82)
        for btn in candidateButtons {
            btn.setTitleColor(candColor, for: .normal)
        }
        for div in candidateDividers {
            div.backgroundColor = divColor
        }
        diagLabel.textColor = textCol.withAlphaComponent(0.55)
        diagToggleButton.tintColor = diagnosticsEnabled
            ? UIColor.systemGreen.withAlphaComponent(0.65)
            : textCol.withAlphaComponent(0.22)
    }

    @objc private func toggleDiagnostics() {
        diagnosticsEnabled.toggle()
        keyCanvas.showTapDots = diagnosticsEnabled
        diagLabel.isHidden = !diagnosticsEnabled
        updateThemeAppearance()
    }

    private func spawnRootDiagDot(at pt: CGPoint, color: UIColor) {
        let dot = CALayer()
        let r: CGFloat = 7
        dot.frame = CGRect(x: pt.x - r, y: pt.y - r, width: r * 2, height: r * 2)
        dot.cornerRadius = r
        dot.zPosition = 200
        dot.backgroundColor = color.withAlphaComponent(0.9).cgColor
        view.layer.addSublayer(dot)
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 1.0
        fade.toValue = 0.0
        fade.duration = 1.4
        fade.fillMode = .forwards
        fade.isRemovedOnCompletion = false
        dot.add(fade, forKey: "fade")
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.45) {
            dot.removeFromSuperlayer()
        }
    }

    private func reloadLayoutFromRust() {
        guard let snap = engine.exportLayout() else { return }
        self.currentLayout = snap
        let rkt = textDocumentProxy.returnKeyType ?? .default
        keyCanvas.renderLayout(snap, showGlobe: self.needsInputModeSwitchKey, returnKeyType: rkt)
    }

    private func applyAction(_ payload: CrispActionPayload) {
        if payload.globe {
            advanceToNextInputMode()
            return
        }
        if payload.delete_back > 0 || !payload.insert.isEmpty || payload.cursor_delta != 0 {
            lastSelfMutationUptime = ProcessInfo.processInfo.systemUptime
        }
        if payload.delete_back > 0 {
            for _ in 0..<payload.delete_back {
                textDocumentProxy.deleteBackward()
            }
        }
        if !payload.insert.isEmpty {
            if payload.insert.count > 1 && payload.insert.hasSuffix("\n") {
                let prefix = String(payload.insert.dropLast())
                textDocumentProxy.insertText(prefix)
                textDocumentProxy.insertText("\n")
            } else {
                textDocumentProxy.insertText(payload.insert)
            }
        }
        if payload.cursor_delta != 0 {
            textDocumentProxy.adjustTextPosition(byCharacterOffset: payload.cursor_delta)
        }
        if payload.layout_changed {
            reloadLayoutFromRust()
        }
        lastEngineActiveWord = payload.active_word
        updateCandidateBar(candidates: payload.candidates, autoIndex: payload.auto_index, activeWord: payload.active_word)
    }

    private func updateCandidateBar(candidates: [String], autoIndex: Int, activeWord: String = "") {
        let theme = resolvedTheme()
        let isLight = (theme == .light)
        let normalColor = isLight ? UIColor(white: 0.0, alpha: 0.78) : UIColor(white: 1.0, alpha: 0.82)
        let activeColor = isLight ? UIColor.black : UIColor.white

        // Apple layout:
        // - While typing a word: [ “literal” | #1 best / autocorrect (center) | #2 alt ]
        // - Pre-tap predictions: [ #2 | #1 most likely (center) | #3 ]
        var displayTitles: [String?] = [nil, nil, nil]
        var engineMap: [Int] = [-1, -1, -1]
        var highlightDisplayIdx = -1

        if !candidates.isEmpty {
            if !activeWord.isEmpty {
                let litIdx = candidates.firstIndex { $0.caseInsensitiveCompare(activeWord) == .orderedSame }
                var others: [Int] = []
                for i in 0..<candidates.count where i != litIdx {
                    others.append(i)
                }
                if let li = litIdx {
                    displayTitles[0] = "“\(candidates[li])”"
                    engineMap[0] = li
                    if let c1 = others.first {
                        displayTitles[1] = candidates[c1]
                        engineMap[1] = c1
                        if autoIndex == c1 { highlightDisplayIdx = 1 }
                    }
                    if others.count >= 2 {
                        displayTitles[2] = candidates[others[1]]
                        engineMap[2] = others[1]
                        if autoIndex == others[1] { highlightDisplayIdx = 2 }
                    }
                } else {
                    // Put #1 best in center, #2 on left, #3 on right
                    displayTitles[1] = candidates[0]
                    engineMap[1] = 0
                    if autoIndex == 0 { highlightDisplayIdx = 1 }
                    if candidates.count >= 2 {
                        displayTitles[0] = candidates[1]
                        engineMap[0] = 1
                        if autoIndex == 1 { highlightDisplayIdx = 0 }
                    }
                    if candidates.count >= 3 {
                        displayTitles[2] = candidates[2]
                        engineMap[2] = 2
                        if autoIndex == 2 { highlightDisplayIdx = 2 }
                    }
                }
            } else {
                // Pre-tap next-word predictions: #1 most likely in CENTER, #2 left, #3 right
                displayTitles[1] = candidates[0]
                engineMap[1] = 0
                if candidates.count >= 2 {
                    displayTitles[0] = candidates[1]
                    engineMap[0] = 1
                }
                if candidates.count >= 3 {
                    displayTitles[2] = candidates[2]
                    engineMap[2] = 2
                }
            }
        }
        displayedToEngineSlot = engineMap

        UIView.performWithoutAnimation {
            for i in 0..<3 {
                let btn = candidateButtons[i]
                if let title = displayTitles[i] {
                    btn.setTitle(title, for: .normal)
                    btn.isEnabled = true
                    let isPrimaryAuto = (i == highlightDisplayIdx)
                    btn.titleLabel?.font = .systemFont(ofSize: 17, weight: .regular)
                    btn.setTitleColor(isPrimaryAuto ? activeColor : normalColor, for: .normal)
                    btn.backgroundColor = isPrimaryAuto
                        ? (isLight ? UIColor(white: 1.0, alpha: 0.72) : UIColor(white: 1.0, alpha: 0.14))
                        : .clear
                } else {
                    btn.setTitle("", for: .normal)
                    btn.isEnabled = false
                    btn.backgroundColor = .clear
                }
                btn.layoutIfNeeded()
            }
        }
    }

    @objc private func onCandidateTapped(_ sender: UIButton) {
        hideLearnPromptBar()
        let displayIdx = sender.tag
        guard displayIdx >= 0, displayIdx < displayedToEngineSlot.count else { return }
        let engineSlot = displayedToEngineSlot[displayIdx]
        guard engineSlot >= 0 else { return }
        fireSelectionHaptic()
        if let payload = engine.acceptCandidate(slot: engineSlot) {
            applyAction(payload)
        }
    }
}

// MARK: - MultiThumbCanvasDelegate

extension KeyboardViewController: MultiThumbCanvasDelegate {
    func canvasDidTap(
        xNorm: CGFloat,
        yNorm: CGFloat,
        driftNorm: CGFloat,
        timestampMs: UInt64,
        isLongPress: Bool,
        wasInKeyBox: Bool,
        wasRescuedCancel: Bool,
        nearestLabel: String,
        keyDxNorm: CGFloat,
        keyDyNorm: CGFloat
    ) {
        let t0 = ProcessInfo.processInfo.systemUptime
        hideLearnPromptBar()
        if clickSoundEnabled { UIDevice.current.playInputClick() }
        if isLongPress {
            fireRigidHaptic()
        } else if wasInKeyBox {
            fireTapHaptic(intensity: 0.65)
        } else {
            // Strong heavy thump when landing in a gap between keys for instant muscle-memory feedback
            fireMissHaptic()
        }
        // Guard against engine/text-field desync: if the text before cursor no longer ends with
        // what the engine thinks the active word is, resync cleanly before processing this tap!
        if !lastEngineActiveWord.isEmpty {
            let before = textDocumentProxy.documentContextBeforeInput ?? ""
            if !before.lowercased().hasSuffix(lastEngineActiveWord.lowercased()) {
                lastEngineActiveWord = ""
                engine.syncContext(before)
            }
        }

        let prevActiveBeforeTap = lastEngineActiveWord
        let beforeTextPreTap = textDocumentProxy.documentContextBeforeInput ?? ""
        if prevActiveBeforeTap.isEmpty {
            currentWordPrev = extractLastWord(from: beforeTextPreTap)
            currentWordGapMisses = 0
        }

        let payload = engine.onTap(
            xDown: xNorm,
            yDown: yNorm,
            driftNorm: driftNorm,
            timestampMs: timestampMs,
            isLongPress: isLongPress
        )
        if let payload = payload {
            applyAction(payload)
            if let note = payload.debug_note, note.hasPrefix("DYN:") {
                keyCanvas.spawnWarpRing(xNorm: xNorm, yNorm: yNorm)
            }
        }

        // Record privacy-safe tap + word-commit telemetry
        if !isSensitiveField {
            let epochMs = Int64(Date().timeIntervalSince1970 * 1000.0)
            let dxR = Double((keyDxNorm * 100.0).rounded() / 100.0)
            let dyR = Double((keyDyNorm * 100.0).rounded() / 100.0)
            let xR = Double((xNorm * 1000.0).rounded() / 1000.0)
            let yR = Double((yNorm * 1000.0).rounded() / 1000.0)
            var tapEv: [String: Any] = [
                "t": "tap",
                "k": nearestLabel.lowercased(),
                "x": xR,
                "y": yR,
                "dx": dxR,
                "dy": dyR,
                "hit": wasInKeyBox,
                "rescued": wasRescuedCancel,
                "ts": epochMs,
            ]
            if let post = payload?.posture, !post.isEmpty {
                tapEv["posture"] = post
            }
            if let note = payload?.debug_note, !note.isEmpty {
                tapEv["note"] = note
            }
            if !wasInKeyBox {
                currentWordGapMisses += 1
                if let act = payload?.active_word, !act.isEmpty, act.count <= 24 {
                    tapEv["w"] = act
                }
            }
            recentTapsRing.append(tapEv)
            if recentTapsRing.count > 20 {
                recentTapsRing.removeFirst(recentTapsRing.count - 20)
            }
            enqueueTelemetry(tapEv)

            if let payload = payload, !prevActiveBeforeTap.isEmpty, payload.active_word.isEmpty {
                let insertedClean = payload.insert.trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(.punctuationCharacters))
                let committed = (payload.delete_back > 0 && !insertedClean.isEmpty) ? insertedClean : prevActiveBeforeTap
                let corrected = (payload.delete_back > 0 && committed.caseInsensitiveCompare(prevActiveBeforeTap) != .orderedSame)
                if corrected || currentWordGapMisses > 0 {
                    var wordEv: [String: Any] = [
                        "t": "word",
                        "raw": prevActiveBeforeTap,
                        "word": committed,
                        "misses": currentWordGapMisses,
                        "corrected": corrected,
                        "ts": epochMs,
                    ]
                    if !currentWordPrev.isEmpty {
                        wordEv["prev"] = currentWordPrev
                    }
                    enqueueTelemetry(wordEv)
                }
                lastCommittedForRetry = committed
                currentWordGapMisses = 0
            }
        }
        let dtMs = (ProcessInfo.processInfo.systemUptime - t0) * 1000.0
        diagTotalTaps += 1
        if !wasInKeyBox { diagGapTaps += 1 }
        if wasRescuedCancel { diagRescuedCancels += 1 }
        let dropped = (payload == nil) || (payload!.insert.isEmpty && payload!.delete_back == 0 && !payload!.layout_changed && !payload!.globe && nearestLabel != "⇧")
        if dropped { diagDrops += 1 }
        if diagnosticsEnabled {
            let zone = wasRescuedCancel ? "EDGE" : (wasInKeyBox ? "KEY" : "GAP")
            let msStr = String(format: "%.1fms", dtMs)
            let post = payload?.posture ?? "2T"
            let note = payload?.debug_note ?? ""
            if !note.isEmpty {
                diagLabel.text = "[\(post)] ⚡\(note) · \(zone) \(msStr)"
                if note.hasPrefix("DYN:") {
                    diagLabel.textColor = UIColor.systemPurple
                } else if note.hasPrefix("RETRO:") || note.hasPrefix("CTX:") {
                    diagLabel.textColor = UIColor.systemCyan
                } else {
                    diagLabel.textColor = UIColor.systemOrange
                }
            } else {
                let act = payload?.active_word ?? ""
                let top = payload?.candidates.first ?? "-"
                let wordInfo = act.isEmpty ? "" : " '\(act)'→\(top)"
                diagLabel.text = "[\(post)] \(nearestLabel)·\(zone)·\(msStr)\(wordInfo) | G:\(diagGapTaps)"
                diagLabel.textColor = (resolvedTheme() == .light ? UIColor.black : UIColor.white).withAlphaComponent(0.55)
            }
        }
    }

    func canvasDidSwipe(normalizedPoints: [CGPoint], timestampMs: UInt64) -> Bool {
        fireSelectionHaptic()
        if let payload = engine.onSwipe(normalizedPoints: normalizedPoints, timestampMs: timestampMs),
           !payload.insert.isEmpty
        {
            applyAction(payload)
            return true
        }
        return false
    }

    func canvasDidTrackpadSpacebar(deltaXNorm: CGFloat) {
        let steps = engine.onSpacebarTrackpad(deltaXNorm: deltaXNorm)
        if steps != 0 {
            lastSelfMutationUptime = ProcessInfo.processInfo.systemUptime
            textDocumentProxy.adjustTextPosition(byCharacterOffset: steps)
            fireSelectionHaptic()
            updateCandidateBar(candidates: [], autoIndex: -1)
        }
    }

    func canvasDidScrubBackspace(totalDeltaXNorm: CGFloat) {
        fireRigidHaptic()
        if let payload = engine.onBackspaceScrub(deltaXNorm: totalDeltaXNorm) {
            applyAction(payload)
        }
    }

    func canvasDidRepeatBackspace(wholeWord: Bool) {
        fireTapHaptic(intensity: 0.65)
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

    func canvasDidTapEmojiButton() {
        fireTapHaptic(intensity: 0.65)
        togglePaletteDrawer()
    }

    func canvasDidTapRetryButton() {
        fireSelectionHaptic()
        if let payload = engine.cycleLastWord() {
            applyAction(payload)
            if !isSensitiveField {
                let toWord = payload.insert.trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(.punctuationCharacters))
                if !toWord.isEmpty {
                    var ev: [String: Any] = [
                        "t": "retry",
                        "from": lastCommittedForRetry,
                        "to": toWord,
                        "ts": Int64(Date().timeIntervalSince1970 * 1000.0),
                    ]
                    if !currentWordPrev.isEmpty {
                        ev["prev"] = currentWordPrev
                    }
                    enqueueTelemetry(ev)
                    lastCommittedForRetry = toWord
                }
            }
        }
    }

    func canvasDidTapFlagButton() {
        fireRigidHaptic()
        let before = String((textDocumentProxy.documentContextBeforeInput ?? "").suffix(100))
        let flagEv: [String: Any] = [
            "t": "flag",
            "before": before,
            "active": lastEngineActiveWord,
            "lastCommitted": lastCommittedForRetry,
            "recentTaps": recentTapsRing,
            "ts": Int64(Date().timeIntervalSince1970 * 1000.0),
        ]
        if !isSensitiveField {
            telemetryQueue.append(flagEv)
            saveTelemetryQueue()
            telemetryBackoffUntil = 0
            flushTelemetryIfNeeded(force: true)
        }
        let prevDiag = diagLabel.text
        let wasHidden = diagLabel.isHidden
        diagLabel.isHidden = false
        diagLabel.text = "🚩 Flagged for review! (hold 🚩 for My Words)"
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.8) { [weak self] in
            guard let self = self else { return }
            self.diagLabel.text = prevDiag
            self.diagLabel.isHidden = wasHidden
        }
    }

    func canvasDidLongPressFlagButton() {
        fireSelectionHaptic()
        openDictReviewDrawer()
    }
}

// MARK: - 120Hz CoreAnimation Multi-Thumb + Glowing Swipe Ribbon Surface

protocol MultiThumbCanvasDelegate: AnyObject {
    func canvasDidTap(
        xNorm: CGFloat,
        yNorm: CGFloat,
        driftNorm: CGFloat,
        timestampMs: UInt64,
        isLongPress: Bool,
        wasInKeyBox: Bool,
        wasRescuedCancel: Bool,
        nearestLabel: String,
        keyDxNorm: CGFloat,
        keyDyNorm: CGFloat
    )
    func canvasDidSwipe(normalizedPoints: [CGPoint], timestampMs: UInt64) -> Bool
    func canvasDidTrackpadSpacebar(deltaXNorm: CGFloat)
    func canvasDidScrubBackspace(totalDeltaXNorm: CGFloat)
    func canvasDidRepeatBackspace(wholeWord: Bool)
    func canvasDidExpandFullWidth()
    func canvasDidTapEmojiButton()
    func canvasDidTapRetryButton()
    func canvasDidTapFlagButton()
    func canvasDidLongPressFlagButton()
}

final class MultiThumbCanvasView: UIView {
    weak var delegate: MultiThumbCanvasDelegate?
    var swipeEnabled: Bool = true
    var showTapDots: Bool = true
    var totalTouchesBegan: Int = 0
    private var symbolCache: [String: UIImage] = [:]

    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        // Expand vertical hit target ±8pt so tapping slightly above Q..P or below Row 4 is never a dead click
        let expanded = bounds.insetBy(dx: -4, dy: -8)
        return expanded.contains(point)
    }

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
    private var returnKeyType: UIReturnKeyType = .default
    private var theme: CrispTheme = .dark
    private var keyLayers: [CALayer] = []
    private let popupLayer = CATextLayer()
    private let swipeRibbonLayer = CAShapeLayer()
    private var expandGutterRect: CGRect?
    private var emojiKeyRect: CGRect?
    private var retryKeyRect: CGRect?
    private var activeTouches: [ObjectIdentifier: ActiveTouchState] = [:]

    override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        isExclusiveTouch = false
        // Non-zero alpha ensures BackBoard XPC hit-testing delivers touches in transparent gaps between keycaps
        backgroundColor = UIColor(white: 0.0, alpha: 0.01)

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
            renderLayout(snap, showGlobe: showGlobe, returnKeyType: returnKeyType)
        }
    }

    func applyTheme(_ theme: CrispTheme) {
        self.theme = theme
        swipeRibbonLayer.strokeColor = (theme == .cyber)
            ? UIColor.systemOrange.withAlphaComponent(0.9).cgColor
            : UIColor.systemCyan.withAlphaComponent(0.85).cgColor
        if let snap = layoutSnapshot {
            renderLayout(snap, showGlobe: showGlobe, returnKeyType: returnKeyType)
        }
    }

    func renderLayout(_ snap: CrispLayoutSnapshot, showGlobe: Bool, returnKeyType: UIReturnKeyType = .default) {
        self.layoutSnapshot = snap
        self.showGlobe = showGlobe
        self.returnKeyType = returnKeyType
        CATransaction.begin()
        CATransaction.setDisableActions(true)

        keyLayers.forEach { $0.removeFromSuperlayer() }
        keyLayers.removeAll(keepingCapacity: true)
        expandGutterRect = nil
        emojiKeyRect = nil
        retryKeyRect = nil

        let W = bounds.width
        let H = bounds.height
        guard W > 10, H > 10 else {
            CATransaction.commit()
            return
        }

        let (alphaFill, specialFill, accentFill, textColor, _) = paletteColors()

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

            // Full-width bottom-left 123 / ABC button (symmetrical with Return on the right)
            if key.kind == "symbols" && snap.one_handed == 0 {
                let symFrame = CGRect(x: 0.0166 * W, y: key.y * H, width: 0.2310 * W, height: key.h * H)
                let symLayer = makeKeycapLayer(frame: symFrame, fill: specialFill)
                let symTxt = makeCenteredTextLayer(
                    text: snap.symbols_mode ? "ABC" : "123",
                    fontSize: 17,
                    color: UIColor(cgColor: textColor),
                    in: symFrame.size
                )
                symLayer.addSublayer(symTxt)
                layer.addSublayer(symLayer)
                keyLayers.append(symLayer)
                continue
            }

            // Left third of the spacebar zone is a dedicated Retry/Cycle Autocorrect button (`↻`) for the left thumb;
            // right two-thirds is the CrispKey spacebar for the right thumb!
            if key.kind == "space" && snap.one_handed == 0 {
                let retryFrame = CGRect(x: 0.2620 * W, y: key.y * H, width: 0.1450 * W, height: key.h * H)
                let spaceFrame = CGRect(x: 0.4205 * W, y: key.y * H, width: 0.3170 * W, height: key.h * H)
                retryKeyRect = retryFrame

                let retryLayer = makeKeycapLayer(frame: retryFrame, fill: specialFill)
                let leftSymPrimary = snap.symbols_mode ? "flag" : "arrow.trianglehead.2.clockwise"
                let leftSymFallback = snap.symbols_mode ? "flag.fill" : "arrow.2.circlepath"
                if let img = renderedSymbolImage(
                    named: leftSymPrimary,
                    pointSize: 18,
                    color: UIColor(cgColor: textColor)
                ) ?? renderedSymbolImage(
                    named: leftSymFallback,
                    pointSize: 18,
                    color: UIColor(cgColor: textColor)
                ) {
                    let iconLayer = CALayer()
                    iconLayer.contents = img.cgImage
                    iconLayer.contentsGravity = .center
                    iconLayer.contentsScale = img.scale
                    iconLayer.frame = CGRect(origin: .zero, size: retryFrame.size)
                    retryLayer.addSublayer(iconLayer)
                }
                layer.addSublayer(retryLayer)
                keyLayers.append(retryLayer)

                let spaceLayer = makeKeycapLayer(frame: spaceFrame, fill: alphaFill)
                let labelColor = UIColor(cgColor: textColor).withAlphaComponent(theme == .light ? 0.34 : 0.42)
                let spaceTxt = makeCenteredTextLayer(
                    text: "CrispKey",
                    fontSize: 13,
                    weight: .medium,
                    color: labelColor,
                    in: spaceFrame.size
                )
                spaceLayer.addSublayer(spaceTxt)
                layer.addSublayer(spaceLayer)
                keyLayers.append(spaceLayer)
                continue
            }

            let frame: CGRect
            if key.kind == "return" && snap.one_handed == 0 {
                frame = CGRect(x: 0.7525 * W, y: key.y * H, width: 0.2310 * W, height: key.h * H)
            } else {
                frame = CGRect(x: key.x * W, y: key.y * H, width: key.w * W, height: key.h * H)
            }
            let isShiftActive = key.kind == "shift" && (snap.shift == "shift" || snap.shift == "caps")
            let isReturnAction = key.kind == "return" && isAccentReturnKey(returnKeyType)
            let fill: CGColor
            if isReturnAction {
                fill = UIColor.systemBlue.cgColor
            } else if isShiftActive {
                fill = (theme == .light) ? alphaFill : ((theme == .cyber || theme == .oled) ? accentFill : alphaFill)
            } else if key.kind == "char" || key.kind == "space" {
                fill = alphaFill
            } else {
                fill = specialFill
            }

            let bg = makeKeycapLayer(frame: frame, fill: fill)
            let glyphColor: UIColor
            if isReturnAction {
                glyphColor = .white
            } else if isShiftActive && (theme == .cyber || theme == .oled) {
                glyphColor = .black
            } else {
                glyphColor = UIColor(cgColor: textColor)
            }

            if let symName = sfSymbolName(for: key, shiftMode: snap.shift),
               let img = renderedSymbolImage(named: symName, pointSize: key.kind == "return" ? 19 : 20, color: glyphColor)
            {
                let iconLayer = CALayer()
                iconLayer.contents = img.cgImage
                iconLayer.contentsGravity = .center
                iconLayer.contentsScale = img.scale
                iconLayer.frame = CGRect(origin: .zero, size: frame.size)
                bg.addSublayer(iconLayer)
            } else {
                let title = displayTitle(for: key, shiftMode: snap.shift)
                if !title.isEmpty {
                    let isSpace = (key.kind == "space")
                    let labelColor = isSpace
                        ? glyphColor.withAlphaComponent(theme == .light ? 0.34 : 0.42)
                        : glyphColor
                    let txt = makeCenteredTextLayer(
                        text: title,
                        fontSize: isSpace ? 13 : ((key.kind == "char") ? 22.5 : 17),
                        weight: isSpace ? .medium : .regular,
                        color: labelColor,
                        in: frame.size
                    )
                    bg.addSublayer(txt)
                }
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
                UIColor(white: 1.0, alpha: 0.96).cgColor,
                UIColor(white: 1.0, alpha: 0.92).cgColor,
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
                UIColor(white: 1.0, alpha: 0.16).cgColor,
                UIColor(white: 1.0, alpha: 0.16).cgColor,
                UIColor.white.cgColor,
                UIColor.white.cgColor,
                UIColor(white: 0.62, alpha: 1.0).cgColor
            )
        }
    }

    private func makeKeycapLayer(frame: CGRect, fill: CGColor) -> CALayer {
        let bg = CALayer()
        bg.frame = frame
        bg.cornerRadius = 10.5
        bg.cornerCurve = .continuous
        bg.backgroundColor = fill
        if theme == .oled {
            bg.borderWidth = 0.8
            bg.borderColor = UIColor(white: 0.22, alpha: 1.0).cgColor
        } else {
            bg.shadowColor = UIColor.black.cgColor
            bg.shadowOffset = CGSize(width: 0, height: 1)
            bg.shadowOpacity = (theme == .light) ? 0.12 : 0.20
            bg.shadowRadius = 0.5
        }
        return bg
    }

    private func makeCenteredTextLayer(
        text: String,
        fontSize: CGFloat,
        weight: UIFont.Weight = .regular,
        color: UIColor,
        in size: CGSize
    ) -> CATextLayer {
        let font = UIFont.systemFont(ofSize: fontSize, weight: weight)
        let attr = NSAttributedString(string: text, attributes: [
            .font: font,
            .foregroundColor: color,
        ])
        let measured = attr.size()
        let w = ceil(measured.width)
        let h = ceil(measured.height)
        let txt = CATextLayer()
        txt.contentsScale = UIScreen.main.scale
        txt.frame = CGRect(
            x: floor((size.width - w) * 0.5),
            y: floor((size.height - h) * 0.5),
            width: w,
            height: h
        )
        txt.string = attr
        return txt
    }

    private func sfSymbolName(for key: CrispKeyCap, shiftMode: String) -> String? {
        switch key.kind {
        case "shift":
            if shiftMode == "caps" { return "capslock.fill" }
            if shiftMode == "shift" { return "shift.fill" }
            return "shift"
        case "backspace":
            return "delete.left"
        case "globe":
            return "globe"
        case "return":
            return returnKeyTitle(returnKeyType) == nil ? "return" : nil
        default:
            return nil
        }
    }

    private func isAccentReturnKey(_ type: UIReturnKeyType) -> Bool {
        switch type {
        case .search, .go, .google, .yahoo, .send, .done, .join, .route, .continue:
            return true
        default:
            return false
        }
    }

    private func returnKeyTitle(_ type: UIReturnKeyType) -> String? {
        switch type {
        case .search, .google, .yahoo: return "search"
        case .go: return "go"
        case .send: return "send"
        case .done: return "done"
        case .next: return "next"
        case .join: return "join"
        case .route: return "route"
        case .continue: return "continue"
        default: return nil
        }
    }

    private func renderedSymbolImage(named name: String, pointSize: CGFloat, color: UIColor) -> UIImage? {
        let key = "\(name)_\(Int(pointSize))_\(color.description)"
        if let cached = symbolCache[key] { return cached }
        let cfg = UIImage.SymbolConfiguration(pointSize: pointSize, weight: .regular)
        guard let sym = UIImage(systemName: name, withConfiguration: cfg) else { return nil }
        let tinted = sym.withTintColor(color, renderingMode: .alwaysOriginal)
        let format = UIGraphicsImageRendererFormat()
        format.scale = UIScreen.main.scale
        format.opaque = false
        let img = UIGraphicsImageRenderer(size: tinted.size, format: format).image { _ in
            tinted.draw(at: .zero)
        }
        symbolCache[key] = img
        return img
    }

    private func displayTitle(for key: CrispKeyCap, shiftMode: String) -> String {
        switch key.kind {
        case "shift": return shiftMode == "caps" ? "⇪" : "⇧"
        case "backspace": return "⌫"
        case "symbols": return (layoutSnapshot?.symbols_mode ?? false) ? "ABC" : "123"
        case "globe": return "🌐"
        case "space": return "CrispKey"
        case "return": return returnKeyTitle(returnKeyType) ?? ""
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
            totalTouchesBegan += 1
            let pt = touch.location(in: self)
            if let gRect = expandGutterRect, gRect.contains(pt) {
                delegate?.canvasDidExpandFullWidth()
                continue
            }
            if let eRect = emojiKeyRect, eRect.contains(pt) {
                delegate?.canvasDidTapEmojiButton()
                continue
            }
            if let rRect = retryKeyRect, rRect.insetBy(dx: -3, dy: -4).contains(pt) {
                if layoutSnapshot?.symbols_mode == true {
                    let id = ObjectIdentifier(touch)
                    let timer = Timer.scheduledTimer(withTimeInterval: 0.38, repeats: false) { [weak self] _ in
                        self?.handleLongPressFired(for: id)
                    }
                    activeTouches[id] = ActiveTouchState(
                        downPoint: pt,
                        lastPoint: pt,
                        downTimeMs: nowMs,
                        nearestKind: "sym_flag",
                        pathPoints: [pt],
                        longPressTimer: timer
                    )
                } else {
                    delegate?.canvasDidTapRetryButton()
                }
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
                // Match native iOS (~0.48s) so normal typing never accidentally triggers long-press
                timer = Timer.scheduledTimer(withTimeInterval: 0.48, repeats: false) { [weak self] _ in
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

            let nowMs = UInt64(ProcessInfo.processInfo.systemUptime * 1000.0)
            let holdMs = nowMs >= state.downTimeMs ? (nowMs - state.downTimeMs) : 0
            let spanNorm = hypot((pt.x - state.downPoint.x) / bounds.width, (pt.y - state.downPoint.y) / bounds.height)

            if state.nearestKind == "space" && (state.isTrackpadPanning || (holdMs >= 220 && abs(dxTotalNorm) > 0.03) || abs(dxTotalNorm) > 0.10) {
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
                        && state.cumulativeArcNorm >= 0.28
                        && spanNorm >= 0.14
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
                let swipedOK = delegate?.canvasDidSwipe(normalizedPoints: normPts, timestampMs: nowMs) ?? false
                if !swipedOK {
                    commitTouchTap(state, endPoint: state.downPoint, isLongPress: false)
                }
                continue
            }

            if state.didTriggerLongPress || state.isTrackpadPanning || state.didRepeatBackspace {
                continue
            }
            if state.nearestKind == "sym_flag" {
                delegate?.canvasDidTapFlagButton()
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
            guard let state = activeTouches.removeValue(forKey: id) else { continue }
            state.longPressTimer?.invalidate()
            // Rescue ANY non-swiping, non-longpress touch that iOS cancels (no 240ms cap!)
            if state.nearestKind == "sym_flag" {
                if !state.didTriggerLongPress {
                    delegate?.canvasDidTapFlagButton()
                }
                continue
            }
            if !state.isSwiping && !state.didTriggerLongPress && !state.isTrackpadPanning && !state.didRepeatBackspace {
                commitTouchTap(state, endPoint: state.lastPoint, isLongPress: false, wasRescuedCancel: true)
            }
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
        if state.nearestKind == "sym_flag" {
            delegate?.canvasDidLongPressFlagButton()
            return
        }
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

    private func commitTouchTap(_ state: ActiveTouchState, endPoint: CGPoint, isLongPress: Bool, wasRescuedCancel: Bool = false) {
        guard bounds.width > 0, bounds.height > 0 else { return }
        let xDown = max(0, min(1, state.downPoint.x / bounds.width))
        let yDown = max(0, min(1, state.downPoint.y / bounds.height))
        let dx = (endPoint.x - state.downPoint.x) / bounds.width
        let dy = (endPoint.y - state.downPoint.y) / bounds.height
        let drift = hypot(dx, dy)

        let nearest = findNearestKey(xNorm: xDown, yNorm: yDown)
        let inBox: Bool
        let keyDxNorm: CGFloat
        let keyDyNorm: CGFloat
        if let k = nearest {
            inBox = (xDown >= k.x && xDown <= k.x + k.w && yDown >= k.y && yDown <= k.y + k.h)
            keyDxNorm = (xDown - (k.x + k.w * 0.5)) / max(k.w, 0.001)
            keyDyNorm = (yDown - (k.y + k.h * 0.5)) / max(k.h, 0.001)
        } else {
            inBox = false
            keyDxNorm = 0
            keyDyNorm = 0
        }
        let label = nearest.map { k -> String in
            switch k.kind {
            case "space": return "␣"
            case "backspace": return "⌫"
            case "shift": return "⇧"
            case "return": return "⏎"
            case "symbols": return "123"
            default: return k.label
            }
        } ?? "?"

        if showTapDots {
            spawnTapDot(at: state.downPoint, inBox: inBox, rescued: wasRescuedCancel)
        }

        delegate?.canvasDidTap(
            xNorm: xDown,
            yNorm: yDown,
            driftNorm: drift,
            timestampMs: state.downTimeMs,
            isLongPress: isLongPress,
            wasInKeyBox: inBox,
            wasRescuedCancel: wasRescuedCancel,
            nearestLabel: label,
            keyDxNorm: keyDxNorm,
            keyDyNorm: keyDyNorm
        )
    }

    func spawnWarpRing(xNorm: CGFloat, yNorm: CGFloat) {
        guard showTapDots, bounds.width > 0, bounds.height > 0 else { return }
        let pt = CGPoint(x: xNorm * bounds.width, y: yNorm * bounds.height)
        let ring = CALayer()
        let r: CGFloat = 11
        ring.frame = CGRect(x: pt.x - r, y: pt.y - r, width: r * 2, height: r * 2)
        ring.cornerRadius = r
        ring.zPosition = 98
        ring.borderWidth = 2.5
        ring.borderColor = UIColor.systemPurple.cgColor
        ring.backgroundColor = UIColor.systemPurple.withAlphaComponent(0.28).cgColor
        layer.addSublayer(ring)

        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 1.0
        fade.toValue = 0.0
        fade.duration = 1.4
        fade.fillMode = .forwards
        fade.isRemovedOnCompletion = false
        ring.add(fade, forKey: "fade")
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.45) {
            ring.removeFromSuperlayer()
        }
    }

    private func spawnTapDot(at pt: CGPoint, inBox: Bool, rescued: Bool) {
        let dot = CALayer()
        let r: CGFloat = 6
        dot.frame = CGRect(x: pt.x - r, y: pt.y - r, width: r * 2, height: r * 2)
        dot.cornerRadius = r
        dot.zPosition = 95
        if rescued {
            dot.backgroundColor = UIColor.systemCyan.withAlphaComponent(0.9).cgColor
        } else if inBox {
            dot.backgroundColor = UIColor.systemGreen.withAlphaComponent(0.75).cgColor
        } else {
            dot.backgroundColor = UIColor.systemOrange.withAlphaComponent(0.9).cgColor
        }
        layer.addSublayer(dot)

        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 1.0
        fade.toValue = 0.0
        fade.duration = 1.2
        fade.fillMode = .forwards
        fade.isRemovedOnCompletion = false
        dot.add(fade, forKey: "fade")
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.25) {
            dot.removeFromSuperlayer()
        }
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
