import AlarmKit
import Foundation

/// Compiled into both the app and the widget extension, which decode the same value.
@available(iOS 26.0, *)
struct RecipeTimer: AlarmMetadata {
    let recipe: String
    let recipeServerID: String?
}
