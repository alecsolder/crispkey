import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        configurationForConnecting connectingSceneSession: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let config = UISceneConfiguration(name: "Default Configuration", sessionRole: connectingSceneSession.role)
        config.delegateClass = SceneDelegate.self
        return config
    }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(
        _ scene: UIScene,
        willConnectTo session: UISceneSession,
        options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let win = UIWindow(windowScene: windowScene)
        win.rootViewController = UINavigationController(rootViewController: HostViewController())
        win.makeKeyAndVisible()
        self.window = win
    }
}

final class HostViewController: UIViewController {
    private static let appGroupID = "group.dev.crispkey.shared"
    private let prefs = UserDefaults(suiteName: HostViewController.appGroupID)
    private let playgroundField = UITextView()
    private let snippetTriggerField = UITextField()
    private let snippetExpansionField = UITextField()

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "CrispKey v3 (Rust + 120Hz)"
        view.backgroundColor = .systemGroupedBackground

        let scroll = UIScrollView()
        scroll.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(scroll)

        let stack = UIStackView()
        stack.axis = .vertical
        stack.spacing = 14
        stack.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(stack)

        let banner = UILabel()
        banner.numberOfLines = 0
        banner.font = .systemFont(ofSize: 13, weight: .regular)
        banner.textColor = .secondaryLabel
        banner.text = """
        • Enable in Settings → General → Keyboard → Keyboards → Add New Keyboard… → CrispKey (turn on Allow Full Access for keystroke haptics).
        • 100% Offline Privacy (0 network requests, 0 telemetry).
        • 20,950-word Rust POPCNT Trie (<4 MB RAM), 2D Gaussian Tap Beam Search + Zero-Conflict DTW Swipe, ::emoji search, 1-tap undo.
        """
        stack.addArrangedSubview(banner)

        stack.addArrangedSubview(makeToggleRow(title: "Dedicated Top Number Row", key: "showNumberRow", defaultVal: false))
        stack.addArrangedSubview(makeToggleRow(title: "Local Spatial Autocorrect", key: "autocorrect", defaultVal: true))
        stack.addArrangedSubview(makeToggleRow(title: "Zero-Conflict DTW Glide / Swipe", key: "swipeEnabled", defaultVal: true))
        stack.addArrangedSubview(makeToggleRow(title: "Keystroke Haptics", key: "haptics", defaultVal: true))

        // Theme Picker
        let themeSeg = UISegmentedControl(items: ["Auto", "OLED", "Dark", "Light", "Cyber"])
        let themes = ["auto", "oled", "dark", "light", "cyber"]
        let curTheme = prefs?.string(forKey: "theme") ?? "auto"
        themeSeg.selectedSegmentIndex = themes.firstIndex(of: curTheme) ?? 0
        themeSeg.addAction(UIAction { [weak self] act in
            guard let seg = act.sender as? UISegmentedControl else { return }
            self?.prefs?.set(themes[seg.selectedSegmentIndex], forKey: "theme")
        }, for: .valueChanged)
        stack.addArrangedSubview(makeLabeledControl("Theme", control: themeSeg))

        // One-Handed Pro Max Docking
        let handSeg = UISegmentedControl(items: ["Full Width", "Left Dock", "Right Dock"])
        handSeg.selectedSegmentIndex = prefs?.integer(forKey: "oneHandedMode") ?? 0
        handSeg.addAction(UIAction { [weak self] act in
            guard let seg = act.sender as? UISegmentedControl else { return }
            self?.prefs?.set(seg.selectedSegmentIndex, forKey: "oneHandedMode")
        }, for: .valueChanged)
        stack.addArrangedSubview(makeLabeledControl("One-Handed Reach", control: handSeg))

        // Custom Text Snippet Adder
        snippetTriggerField.placeholder = "Shortcut (e.g. addr)"
        snippetTriggerField.borderStyle = .roundedRect
        snippetTriggerField.autocapitalizationType = .none
        snippetExpansionField.placeholder = "Expands to…"
        snippetExpansionField.borderStyle = .roundedRect
        let addBtn = UIButton(type: .system)
        addBtn.setTitle("Save Custom Snippet", for: .normal)
        addBtn.addAction(UIAction { [weak self] _ in
            guard let self = self,
                  let trig = self.snippetTriggerField.text?.trimmingCharacters(in: .whitespaces),
                  let exp = self.snippetExpansionField.text,
                  !trig.isEmpty, !exp.isEmpty
            else { return }
            var dict = (self.prefs?.dictionary(forKey: "customSnippets") as? [String: String]) ?? [:]
            dict[trig] = exp
            self.prefs?.set(dict, forKey: "customSnippets")
            self.snippetTriggerField.text = ""
            self.snippetExpansionField.text = ""
        }, for: .touchUpInside)
        let snipRow = UIStackView(arrangedSubviews: [snippetTriggerField, snippetExpansionField, addBtn])
        snipRow.axis = .vertical
        snipRow.spacing = 8
        stack.addArrangedSubview(snipRow)

        // Live Typing Test Playground
        playgroundField.font = .systemFont(ofSize: 17)
        playgroundField.layer.cornerRadius = 12
        playgroundField.backgroundColor = .secondarySystemGroupedBackground
        playgroundField.textContainerInset = UIEdgeInsets(top: 12, left: 10, bottom: 12, right: 10)
        playgroundField.heightAnchor.constraint(equalToConstant: 140).isActive = true
        stack.addArrangedSubview(playgroundField)

        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: view.bottomAnchor),

            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor, constant: 16),
            stack.leadingAnchor.constraint(equalTo: scroll.frameLayoutGuide.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: scroll.frameLayoutGuide.trailingAnchor, constant: -16),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor, constant: -24),
        ])
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        playgroundField.becomeFirstResponder()
    }

    private func makeLabeledControl(_ title: String, control: UIView) -> UIView {
        let box = UIStackView()
        box.axis = .vertical
        box.spacing = 6
        let lbl = UILabel()
        lbl.text = title
        lbl.font = .systemFont(ofSize: 14, weight: .semibold)
        box.addArrangedSubview(lbl)
        box.addArrangedSubview(control)
        return box
    }

    private func makeToggleRow(title: String, key: String, defaultVal: Bool) -> UIView {
        let row = UIStackView()
        row.axis = .horizontal
        row.alignment = .center
        let label = UILabel()
        label.text = title
        label.font = .systemFont(ofSize: 16, weight: .medium)
        let toggle = UISwitch()
        toggle.isOn = prefs?.object(forKey: key) as? Bool ?? defaultVal
        toggle.addAction(UIAction { [weak self] action in
            guard let sw = action.sender as? UISwitch else { return }
            self?.prefs?.set(sw.isOn, forKey: key)
        }, for: .valueChanged)
        row.addArrangedSubview(label)
        row.addArrangedSubview(toggle)
        return row
    }
}
