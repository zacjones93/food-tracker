import SwiftUI

@main
struct FoodTrackerApp: App {
    @UIApplicationDelegateAdaptor(FoodTrackerAppDelegate.self) private var appDelegate
    @State private var auth = AuthStore()
    @State private var store = FoodTrackerStore(dinnerWidget: DinnerWidgetPublisher())
    @State private var connectivity = ConnectivityMonitor()
    @State private var pushNotifications = PushNotificationCoordinator()
    @State private var deepLinks = DeepLinkRouter()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(auth)
                .environment(store)
                .environment(connectivity)
                .environment(pushNotifications)
                .environment(deepLinks)
                .tint(Color.foodAccent)
                .preferredColorScheme(nil)
                .task { appDelegate.connect(to: pushNotifications) }
                .onOpenURL { deepLinks.handle($0) }
                .onChange(of: auth.session?.user.id) { previousUserID, userID in
                    // Session ended (sign-out or revoked): keep this account's dinners off the Home Screen.
                    if previousUserID != nil, userID == nil { store.deactivateWorkspace() }
                }
                .onChange(of: scenePhase) { _, phase in
                    if phase == .active { store.refreshDinnerWidget() }
                }
        }
    }
}
