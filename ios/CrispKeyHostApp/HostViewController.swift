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
    private let playgroundField = UITextView()

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "CrispKey (Aria Core)"
        view.backgroundColor = .systemGroupedBackground

        let stack = UIStackView()
        stack.axis = .vertical
        stack.spacing = 14
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)

        let banner = UILabel()
        banner.numberOfLines = 0
        banner.font = .systemFont(ofSize: 14, weight: .regular)
        banner.textColor = .secondaryLabel
        banner.text = """
        • Powered by Aria (aria-core): 25,000+ word POPCNT succinct trie, elliptical posture+travel touch model, anchored dynamic key targets, 2-word retroactive contextual beam, and DTW swipe.
        • Enable in Settings → General → Keyboard → Keyboards → Add New Keyboard… → CrispKey (enable Allow Full Access for haptics & Typing Lab sync).
        • Tap ↻ on the spacebar to cycle autocorrect; tap 123 → 🚩 to flag misses (long-press 🚩 for My Words & Lab switches); type ::fire: for inline emoji.
        """
        stack.addArrangedSubview(banner)

        playgroundField.font = .systemFont(ofSize: 17)
        playgroundField.layer.cornerRadius = 12
        playgroundField.backgroundColor = .secondarySystemGroupedBackground
        playgroundField.textContainerInset = UIEdgeInsets(top: 12, left: 10, bottom: 12, right: 10)
        playgroundField.heightAnchor.constraint(equalToConstant: 200).isActive = true
        stack.addArrangedSubview(playgroundField)

        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 16),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
        ])
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        playgroundField.becomeFirstResponder()
    }
}
