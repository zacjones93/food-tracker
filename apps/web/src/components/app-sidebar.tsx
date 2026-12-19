"use client"

import { type ComponentType } from "react"
import type { Route } from 'next'
import Image from "next/image"

import {
  Calendar,
  ChefHat,
  BookOpen,
  ClipboardList,
  Settings2,
  ShoppingCart,
  Sparkles,
  ChartBar,
} from "@/components/ui/themed-icons"

import { NavMain } from "@/components/nav-main"
import { NavUser } from "@/components/nav-user"
import { NavTeam } from "@/components/nav-team"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarHeader,
  SidebarRail,
} from "@/components/ui/sidebar"
import { useSessionStore } from "@/state/session"

export type NavItem = {
  title: string
  url: Route
  icon?: ComponentType
}

export type NavMainItem = NavItem & {
  isActive?: boolean
  items?: NavItem[]
}

type Data = {
  user: {
    name: string
    email: string
  }
  navMain: NavMainItem[]
}

// TODO Add a theme switcher
export function AppSidebar({ ...props }: React.ComponentProps<typeof Sidebar>) {
  const { session } = useSessionStore();

  const data: Data = {
    user: {
      name: session?.user?.firstName || "User",
      email: session?.user?.email || "user@example.com",
    },
    navMain: [
      {
        title: "Food Schedule",
        url: "/schedule",
        icon: Calendar,
        isActive: true,
      },
      {
        title: "Groceries",
        url: "/groceries",
        icon: ShoppingCart,
      },
      {
        title: "Recipes",
        url: "/recipes",
        icon: ChefHat,
      },
      {
        title: "AI Assistant",
        url: "/ai-assistant",
        icon: Sparkles,
        items: [
          {
            title: "AI Usage",
            url: "/ai-assistant/usage",
          },
          {
            title: "New Chat",
            url: "/ai-assistant",
          },
        ],
      },
      {
        title: "Meal Stats",
        url: "/meal-stats",
        icon: ChartBar,
      },
      {
        title: "Recipe Books",
        url: "/recipe-books",
        icon: BookOpen,
      },
      {
        title: "Grocery Templates",
        url: "/grocery-templates",
        icon: ClipboardList,
      },
      {
        title: "Settings",
        url: "/settings",
        icon: Settings2,
        items: [
          {
            title: "Profile",
            url: "/settings",
          },
          {
            title: "Sessions",
            url: "/settings/sessions",
          },
          {
            title: "Team",
            url: "/settings/teams",
          },
        ],
      },
    ],
  }

  return (
    <Sidebar collapsible="icon" {...props}>
      <SidebarHeader className="border-b border-sidebar-border">
        <div className="flex items-center gap-3 px-2 py-4">
          <div className="flex size-8 items-center justify-center overflow-hidden rounded-lg bg-[#3B1F43] shadow-mystic-sm">
            <Image
              src="/assets/logo.png"
              alt="List To Ladle"
              width={32}
              height={32}
              className="size-8"
            />
          </div>
          <span className="font-heading text-xl font-semibold text-mystic-800 dark:text-cream-100 group-data-[collapsible=icon]:hidden">
            List To Ladle
          </span>
        </div>
      </SidebarHeader>
      <SidebarContent>
        <NavMain items={data.navMain} />
      </SidebarContent>
      <SidebarFooter>
        <NavTeam />
        <NavUser />
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  )
}
