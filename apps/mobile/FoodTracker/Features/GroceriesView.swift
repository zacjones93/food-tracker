import SwiftUI

/// Shopping mode: check off a week's list in the store. List management stays in the week editor.
struct GroceriesView: View {
    @Environment(FoodTrackerStore.self) private var store
    @Environment(AuthStore.self) private var auth
    @Environment(ConnectivityMonitor.self) private var connectivity
    @AppStorage("groceries.showsCompleted") private var showsCompleted = false
    @State private var selectedWeekID: String?
    @State private var lastToggle: GroceryToggle?
    @State private var showingListEditor = false

    var body: some View {
        let week = GroceryShopping.resolveWeek(selectedID: selectedWeekID, in: store.weeks)
        ScrollView {
            VStack(alignment: .leading, spacing: FoodSpacing.large) {
                ScreenHeaderWithStatus(
                    eyebrow: "Shopping",
                    title: "Groceries",
                    detail: "Tap an item when it's in the cart.",
                    pendingCount: store.pendingCount,
                    isOnline: connectivity.isOnline,
                    isSyncing: store.isSyncing,
                    isLoading: store.isInitialLoading || store.isRefreshing
                )

                if store.isInitialLoading {
                    FoodListSkeleton(accessibilityLabel: "Loading groceries", rowCount: 5)
                        .foodSurface()
                } else if let week {
                    weekPicker(selected: week)
                    shoppingList(for: week)
                } else {
                    FoodEmptyState(
                        symbol: "cart",
                        title: "No week to shop for",
                        detail: "Plan a current or upcoming week, then its grocery list shows up here.",
                        actionTitle: "Go to Plan",
                        action: { store.selectedTab = .schedule }
                    )
                    .frame(minHeight: 320)
                }
            }
            .padding(.horizontal, FoodSpacing.medium)
            .padding(.vertical, FoodSpacing.large)
        }
        .background(Color.foodPaper)
        .navigationTitle("Groceries")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if let week, canEditGroceries {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Edit list", systemImage: "square.and.pencil") { showingListEditor = true }
                        .accessibilityHint("Opens \(week.name) to add, edit, or move items")
                }
            }
        }
        .navigationDestination(isPresented: $showingListEditor) {
            if let week { WeekDetailView(weekID: week.id, initialSection: .groceries) }
        }
        .safeAreaInset(edge: .bottom) {
            if let lastToggle {
                undoBar(lastToggle)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .task(id: lastToggle?.token) {
            guard lastToggle != nil else { return }
            try? await Task.sleep(for: .seconds(5))
            guard !Task.isCancelled else { return }
            withAnimation(.snappy) { lastToggle = nil }
        }
        .task(id: store.activePrincipalID) {
            selectedWeekID = store.activePrincipalID.flatMap {
                UserDefaults.standard.string(forKey: Self.selectedWeekKey(principalID: $0))
            }
        }
        .refreshable {
            guard connectivity.isOnline else { return }
            await store.sync(using: auth.client)
            await store.refresh(using: auth.client)
        }
    }

    private var canEditGroceries: Bool {
        auth.session?.permissions.contains("edit_schedules") == true
    }

    // MARK: Week selection

    @ViewBuilder
    private func weekPicker(selected week: WeekPlan) -> some View {
        let weeks = GroceryShopping.shoppableWeeks(store.weeks)
        Menu {
            Picker("Shopping week", selection: Binding(
                get: { week.id },
                set: { selectWeek(id: $0) }
            )) {
                ForEach(weeks) { option in
                    Text("\(option.emoji) \(option.name)").tag(option.id)
                }
            }
        } label: {
            HStack(spacing: FoodSpacing.medium) {
                Text(week.emoji).font(.title2).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: FoodSpacing.extraSmall) {
                    Text(week.name)
                        .font(.headline)
                        .foregroundStyle(Color.foodDeep)
                    Text(week.status.label)
                        .font(.caption)
                        .foregroundStyle(Color.foodSecondaryInk)
                }
                Spacer()
                if weeks.count > 1 {
                    Image(systemName: "chevron.up.chevron.down")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(Color.foodSecondaryInk)
                }
            }
            .padding(FoodSpacing.medium)
            .frame(minHeight: 44)
            .foodSurface()
        }
        .buttonStyle(.plain)
        .disabled(weeks.count < 2)
        .accessibilityLabel("Shopping week, \(week.name)")
        .accessibilityHint(weeks.count > 1 ? "Choose another week's list" : "")
    }

    private func selectWeek(id: String) {
        selectedWeekID = id
        lastToggle = nil
        guard let principalID = store.activePrincipalID else { return }
        UserDefaults.standard.set(id, forKey: Self.selectedWeekKey(principalID: principalID))
    }

    private static func selectedWeekKey(principalID: String) -> String {
        "groceries.selectedWeek.\(principalID)"
    }

    // MARK: Shopping list

    @ViewBuilder
    private func shoppingList(for week: WeekPlan) -> some View {
        let items = store.groceryItems(for: week.id)
        let progress = GroceryShopping.progress(items)
        let remaining = GroceryShopping.remainingGroups(items)
        let completed = GroceryShopping.completed(items)

        if items.isEmpty {
            FoodEmptyState(
                symbol: "cart.badge.plus",
                title: "Nothing on this list",
                detail: canEditGroceries
                    ? "Add groceries in \(week.name), then shop from here."
                    : "Groceries added to \(week.name) will show up here.",
                actionTitle: canEditGroceries ? "Add groceries" : nil,
                action: canEditGroceries ? { showingListEditor = true } : nil
            )
            .frame(minHeight: 280)
        } else {
            progressCard(progress)

            if !canEditGroceries {
                Label("View only. Ask a team admin for permission to check items off.", systemImage: "eye")
                    .font(.footnote)
                    .foregroundStyle(Color.foodSecondaryInk)
            }

            if progress.isComplete {
                FoodEmptyState(
                    symbol: "checkmark.circle",
                    title: "Everything's in the cart",
                    detail: "Tap an item below if you need to put it back on the list."
                )
                .frame(minHeight: 220)
            }

            ForEach(remaining) { group in
                VStack(alignment: .leading, spacing: FoodSpacing.small) {
                    HStack(spacing: FoodSpacing.small) {
                        Text(group.category.uppercased())
                            .font(.caption.weight(.semibold))
                            .tracking(0.7)
                            .foregroundStyle(Color.foodSecondaryInk)
                        Text(group.items.count, format: .number)
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(Color.foodSecondaryInk)
                            .accessibilityLabel("\(group.items.count) left")
                    }
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(.isHeader)

                    itemList(group.items)
                }
            }

            if !completed.isEmpty {
                DisclosureGroup(isExpanded: $showsCompleted) {
                    itemList(completed)
                        .padding(.top, FoodSpacing.small)
                } label: {
                    Text("In cart · \(completed.count)")
                        .font(.headline)
                        .foregroundStyle(Color.foodDeep)
                        .frame(minHeight: 44)
                }
                .tint(Color.foodSecondaryInk)
            }
        }
    }

    private func progressCard(_ progress: GroceryShopping.Progress) -> some View {
        VStack(alignment: .leading, spacing: FoodSpacing.small) {
            HStack(alignment: .firstTextBaseline) {
                Text("\(progress.checked) of \(progress.total)")
                    .font(.title3.bold().monospacedDigit())
                    .foregroundStyle(Color.foodDeep)
                Text("in cart")
                    .font(.subheadline)
                    .foregroundStyle(Color.foodSecondaryInk)
                Spacer()
                Text(progress.isComplete ? "Done" : "\(progress.remaining) left")
                    .font(.subheadline.weight(.semibold).monospacedDigit())
                    .foregroundStyle(progress.isComplete ? Color.foodSuccess : Color.foodSecondaryInk)
            }
            ProgressView(value: progress.fraction)
                .tint(Color.foodSuccess)
        }
        .padding(FoodSpacing.medium)
        .foodSurface()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(progress.checked) of \(progress.total) items in cart, \(progress.remaining) left")
    }

    private func itemList(_ items: [GroceryItem]) -> some View {
        VStack(spacing: 0) {
            ForEach(items) { item in
                ShoppingRow(item: item, isEnabled: canEditGroceries) { toggle(item) }
                if item.id != items.last?.id { Divider().padding(.leading, 52) }
            }
        }
        .foodSurface()
    }

    // MARK: Checking and undo

    private func toggle(_ item: GroceryItem) {
        withAnimation(.snappy) {
            store.toggleGroceryItem(id: item.id)
            lastToggle = GroceryToggle(itemID: item.id, name: item.name, didCheck: !item.isChecked)
        }
    }

    private func undo(_ toggle: GroceryToggle) {
        withAnimation(.snappy) {
            if let item = store.groceryItems.first(where: { $0.id == toggle.itemID }),
               item.isChecked == toggle.didCheck {
                store.toggleGroceryItem(id: item.id)
            }
            lastToggle = nil
        }
    }

    private func undoBar(_ toggle: GroceryToggle) -> some View {
        HStack(spacing: FoodSpacing.medium) {
            Image(systemName: toggle.didCheck ? "cart.fill.badge.plus" : "arrow.uturn.backward")
                .foregroundStyle(Color.foodPaper)
                .accessibilityHidden(true)
            Text(toggle.didCheck ? "\(toggle.name) in cart" : "\(toggle.name) back on list")
                .font(.subheadline.weight(.medium))
                .foregroundStyle(Color.foodPaper)
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button("Undo") { undo(toggle) }
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(Color.foodPaper)
                .frame(minWidth: 44, minHeight: 44)
        }
        .padding(.horizontal, FoodSpacing.medium)
        .background(Color.foodDeep, in: RoundedRectangle(cornerRadius: FoodRadius.large))
        .padding(.horizontal, FoodSpacing.medium)
        .padding(.bottom, FoodSpacing.small)
        .accessibilityElement(children: .contain)
    }
}

private struct GroceryToggle: Equatable {
    let token = UUID()
    var itemID: String
    var name: String
    var didCheck: Bool
}

private struct ShoppingRow: View {
    let item: GroceryItem
    let isEnabled: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: FoodSpacing.medium) {
                Image(systemName: item.isChecked ? "checkmark.circle.fill" : "circle")
                    .font(.title2)
                    .foregroundStyle(item.isChecked ? Color.foodSuccess : Color.foodSecondaryInk)
                    .frame(width: 28)
                Text(item.name)
                    .font(.body)
                    .strikethrough(item.isChecked)
                    .foregroundStyle(item.isChecked ? Color.foodSecondaryInk : Color.foodDeep)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, FoodSpacing.medium)
            .frame(minHeight: 52)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .sensoryFeedback(.selection, trigger: item.isChecked)
        .accessibilityLabel(item.name)
        .accessibilityValue(item.isChecked ? "In cart" : "Needed")
        .accessibilityHint(isEnabled ? (item.isChecked ? "Double tap to put back on the list" : "Double tap to mark in cart") : "")
    }
}
