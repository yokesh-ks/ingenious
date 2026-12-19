//! The demos the component gallery shows, grouped by component. Generated
//! from `crates/components/src/demos` by listing each demo file under the
//! component whose name it starts with. Ingenious's own components, which
//! are not copied from Rust/UI, are added by hand at the end.

use components::demos::*;

use crate::views::gallery_agent;
use dioxus::prelude::*;

/// One demo: the component it belongs to, its name and what renders it.
pub struct Demo {
    pub component: &'static str,
    pub name: &'static str,
    pub render: fn() -> Element,
}

/// Every demo, sorted by component then name.
pub const DEMOS: &[Demo] = &[
    Demo {
        component: "accordion",
        name: "accordion",
        render: demo_accordion::DemoAccordion,
    },
    Demo {
        component: "accordion",
        name: "accordion_bordered",
        render: demo_accordion_bordered::DemoAccordionBordered,
    },
    Demo {
        component: "accordion",
        name: "accordion_card",
        render: demo_accordion_card::DemoAccordionCard,
    },
    Demo {
        component: "accordion",
        name: "accordion_icons",
        render: demo_accordion_icons::DemoAccordionIcons,
    },
    Demo {
        component: "alert",
        name: "alert",
        render: demo_alert::DemoAlert,
    },
    Demo {
        component: "alert",
        name: "alert_colors",
        render: demo_alert_colors::DemoAlertColors,
    },
    Demo {
        component: "alert_dialog",
        name: "alert_dialog",
        render: demo_alert_dialog::DemoAlertDialog,
    },
    Demo {
        component: "alert_dialog",
        name: "alert_dialog_media",
        render: demo_alert_dialog_media::DemoAlertDialogMedia,
    },
    Demo {
        component: "alert_dialog",
        name: "alert_dialog_small",
        render: demo_alert_dialog_small::DemoAlertDialogSmall,
    },
    Demo {
        component: "alert_dialog",
        name: "alert_dialog_small_media",
        render: demo_alert_dialog_small_media::DemoAlertDialogSmallMedia,
    },
    Demo {
        component: "avatar",
        name: "avatar",
        render: demo_avatar::DemoAvatar,
    },
    Demo {
        component: "avatar",
        name: "avatar_badge",
        render: demo_avatar_badge::DemoAvatarBadge,
    },
    Demo {
        component: "avatar",
        name: "avatar_badge_icon",
        render: demo_avatar_badge_icon::DemoAvatarBadgeIcon,
    },
    Demo {
        component: "avatar",
        name: "avatar_group",
        render: demo_avatar_group::DemoAvatarGroup,
    },
    Demo {
        component: "avatar",
        name: "avatar_group_count",
        render: demo_avatar_group_count::DemoAvatarGroupCount,
    },
    Demo {
        component: "avatar",
        name: "avatar_group_count_icon",
        render: demo_avatar_group_count_icon::DemoAvatarGroupCountIcon,
    },
    Demo {
        component: "avatar",
        name: "avatar_size",
        render: demo_avatar_size::DemoAvatarSize,
    },
    Demo {
        component: "badge",
        name: "badge",
        render: demo_badge::DemoBadge,
    },
    Demo {
        component: "badge",
        name: "badge_colors",
        render: demo_badge_colors::DemoBadgeColors,
    },
    Demo {
        component: "badge",
        name: "badge_custom",
        render: demo_badge_custom::DemoBadgeCustom,
    },
    Demo {
        component: "badge",
        name: "badge_variants",
        render: demo_badge_variants::DemoBadgeVariants,
    },
    Demo {
        component: "breadcrumb",
        name: "breadcrumb",
        render: demo_breadcrumb::DemoBreadcrumb,
    },
    Demo {
        component: "breadcrumb",
        name: "breadcrumb_dropdown",
        render: demo_breadcrumb_dropdown::DemoBreadcrumbDropdown,
    },
    Demo {
        component: "button",
        name: "button",
        render: demo_button::DemoButton,
    },
    Demo {
        component: "button",
        name: "button_disabled",
        render: demo_button_disabled::DemoButtonDisabled,
    },
    Demo {
        component: "button_group",
        name: "button_group",
        render: demo_button_group::DemoButtonGroup,
    },
    Demo {
        component: "button_group",
        name: "button_group_icon",
        render: demo_button_group_icon::DemoButtonGroupIcon,
    },
    Demo {
        component: "button_group",
        name: "button_group_input",
        render: demo_button_group_input::DemoButtonGroupInput,
    },
    Demo {
        component: "button_group",
        name: "button_group_select",
        render: demo_button_group_select::DemoButtonGroupSelect,
    },
    Demo {
        component: "button_group",
        name: "button_group_separator",
        render: demo_button_group_separator::DemoButtonGroupSeparator,
    },
    Demo {
        component: "button_group",
        name: "button_group_sizes",
        render: demo_button_group_sizes::DemoButtonGroupSizes,
    },
    Demo {
        component: "button",
        name: "button_href",
        render: demo_button_href::DemoButtonHref,
    },
    Demo {
        component: "button",
        name: "button_override",
        render: demo_button_override::DemoButtonOverride,
    },
    Demo {
        component: "button",
        name: "button_reactive",
        render: demo_button_reactive::DemoButtonReactive,
    },
    Demo {
        component: "button",
        name: "button_sizes",
        render: demo_button_sizes::DemoButtonSizes,
    },
    Demo {
        component: "button",
        name: "button_stateful",
        render: demo_button_stateful::DemoButtonStateful,
    },
    Demo {
        component: "button",
        name: "button_variants",
        render: demo_button_variants::DemoButtonVariants,
    },
    Demo {
        component: "button",
        name: "button_with_clx",
        render: demo_button_with_clx::DemoButtonWithClx,
    },
    Demo {
        component: "card",
        name: "card",
        render: demo_card::DemoCard,
    },
    Demo {
        component: "card",
        name: "card_action",
        render: demo_card_action::DemoCardAction,
    },
    Demo {
        component: "card",
        name: "card_group",
        render: demo_card_group::DemoCardGroup,
    },
    Demo {
        component: "card",
        name: "card_reverse",
        render: demo_card_reverse::DemoCardReverse,
    },
    Demo {
        component: "card",
        name: "card_sm",
        render: demo_card_sm::DemoCardSm,
    },
    Demo {
        component: "checkbox",
        name: "checkbox",
        render: demo_checkbox::DemoCheckbox,
    },
    Demo {
        component: "collapsible",
        name: "collapsible",
        render: demo_collapsible::DemoCollapsible,
    },
    Demo {
        component: "collapsible",
        name: "collapsible_basic",
        render: demo_collapsible_basic::DemoCollapsibleBasic,
    },
    Demo {
        component: "collapsible",
        name: "collapsible_file_tree",
        render: demo_collapsible_file_tree::DemoCollapsibleFileTree,
    },
    Demo {
        component: "collapsible",
        name: "collapsible_settings",
        render: demo_collapsible_settings::DemoCollapsibleSettings,
    },
    Demo {
        component: "command",
        name: "command",
        render: demo_command::DemoCommand,
    },
    Demo {
        component: "command",
        name: "command_dialog",
        render: demo_command_dialog::DemoCommandDialog,
    },
    Demo {
        component: "dialog",
        name: "dialog",
        render: demo_dialog::DemoDialog,
    },
    Demo {
        component: "dialog",
        name: "dialog_scrollable",
        render: demo_dialog_scrollable::DemoDialogScrollable,
    },
    Demo {
        component: "dialog",
        name: "dialog_sticky_footer",
        render: demo_dialog_sticky_footer::DemoDialogStickyFooter,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu",
        render: demo_dropdown_menu::DemoDropdownMenu,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_destructive",
        render: demo_dropdown_menu_destructive::DemoDropdownMenuDestructive,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_end",
        render: demo_dropdown_menu_end::DemoDropdownMenuEnd,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_end_outer",
        render: demo_dropdown_menu_end_outer::DemoDropdownMenuEndOuter,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_radio",
        render: demo_dropdown_menu_radio::DemoDropdownMenuRadio,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_select",
        render: demo_dropdown_menu_select::DemoDropdownMenuSelect,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_start",
        render: demo_dropdown_menu_start::DemoDropdownMenuStart,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_start_outer",
        render: demo_dropdown_menu_start_outer::DemoDropdownMenuStartOuter,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_user",
        render: demo_dropdown_menu_user::DemoDropdownMenuUser,
    },
    Demo {
        component: "dropdown_menu",
        name: "dropdown_menu_user_icon",
        render: demo_dropdown_menu_user_icon::DemoDropdownMenuUserIcon,
    },
    Demo {
        component: "empty",
        name: "empty",
        render: demo_empty::DemoEmpty,
    },
    Demo {
        component: "empty",
        name: "empty_avatar_group",
        render: demo_empty_avatar_group::DemoEmptyAvatarGroup,
    },
    Demo {
        component: "empty",
        name: "empty_background",
        render: demo_empty_background::DemoEmptyBackground,
    },
    Demo {
        component: "empty",
        name: "empty_card",
        render: demo_empty_card::DemoEmptyCard,
    },
    Demo {
        component: "empty",
        name: "empty_input_group",
        render: demo_empty_input_group::DemoEmptyInputGroup,
    },
    Demo {
        component: "empty",
        name: "empty_muted",
        render: demo_empty_muted::DemoEmptyMuted,
    },
    Demo {
        component: "empty",
        name: "empty_outline",
        render: demo_empty_outline::DemoEmptyOutline,
    },
    Demo {
        component: "field",
        name: "field",
        render: demo_field::DemoField,
    },
    Demo {
        component: "field",
        name: "field_checkbox",
        render: demo_field_checkbox::DemoFieldCheckbox,
    },
    Demo {
        component: "field",
        name: "field_fieldset",
        render: demo_field_fieldset::DemoFieldFieldset,
    },
    Demo {
        component: "field",
        name: "field_input",
        render: demo_field_input::DemoFieldInput,
    },
    Demo {
        component: "field",
        name: "field_input_inline",
        render: demo_field_input_inline::DemoFieldInputInline,
    },
    Demo {
        component: "hover_card",
        name: "hover_card",
        render: demo_hover_card::DemoHoverCard,
    },
    Demo {
        component: "input",
        name: "input",
        render: demo_input::DemoInput,
    },
    Demo {
        component: "input",
        name: "input_copy",
        render: demo_input_copy::DemoInputCopy,
    },
    Demo {
        component: "input_group",
        name: "input_group",
        render: demo_input_group::DemoInputGroup,
    },
    Demo {
        component: "input_group",
        name: "input_group_block",
        render: demo_input_group_block::DemoInputGroupBlock,
    },
    Demo {
        component: "input_group",
        name: "input_group_custom",
        render: demo_input_group_custom::DemoInputGroupCustom,
    },
    Demo {
        component: "input_group",
        name: "input_group_dropdown",
        render: demo_input_group_dropdown::DemoInputGroupDropdown,
    },
    Demo {
        component: "input_group",
        name: "input_group_in_card",
        render: demo_input_group_in_card::DemoInputGroupInCard,
    },
    Demo {
        component: "input_group",
        name: "input_group_kbd",
        render: demo_input_group_kbd::DemoInputGroupKbd,
    },
    Demo {
        component: "input_group",
        name: "input_group_spinner",
        render: demo_input_group_spinner::DemoInputGroupSpinner,
    },
    Demo {
        component: "input_group",
        name: "input_group_text",
        render: demo_input_group_text::DemoInputGroupText,
    },
    Demo {
        component: "input_group",
        name: "input_group_tooltip",
        render: demo_input_group_tooltip::DemoInputGroupTooltip,
    },
    Demo {
        component: "item",
        name: "item",
        render: demo_item::DemoItem,
    },
    Demo {
        component: "item",
        name: "item_dropdown_menu",
        render: demo_item_dropdown_menu::DemoItemDropdownMenu,
    },
    Demo {
        component: "item",
        name: "item_file_upload",
        render: demo_item_file_upload::DemoItemFileUpload,
    },
    Demo {
        component: "item",
        name: "item_group",
        render: demo_item_group::DemoItemGroup,
    },
    Demo {
        component: "item",
        name: "item_media_image",
        render: demo_item_media_image::DemoItemMediaImage,
    },
    Demo {
        component: "item",
        name: "item_variants",
        render: demo_item_variants::DemoItemVariants,
    },
    Demo {
        component: "kbd",
        name: "kbd",
        render: demo_kbd::DemoKbd,
    },
    Demo {
        component: "kbd",
        name: "kbd_button",
        render: demo_kbd_button::DemoKbdButton,
    },
    Demo {
        component: "kbd",
        name: "kbd_input_group",
        render: demo_kbd_input_group::DemoKbdInputGroup,
    },
    Demo {
        component: "label",
        name: "label",
        render: demo_label::DemoLabel,
    },
    Demo {
        component: "popover",
        name: "popover",
        render: demo_popover::DemoPopover,
    },
    Demo {
        component: "popover",
        name: "popover_end",
        render: demo_popover_end::DemoPopoverEnd,
    },
    Demo {
        component: "popover",
        name: "popover_end_outer",
        render: demo_popover_end_outer::DemoPopoverEndOuter,
    },
    Demo {
        component: "popover",
        name: "popover_start",
        render: demo_popover_start::DemoPopoverStart,
    },
    Demo {
        component: "popover",
        name: "popover_start_outer",
        render: demo_popover_start_outer::DemoPopoverStartOuter,
    },
    Demo {
        component: "progress",
        name: "progress",
        render: demo_progress::DemoProgress,
    },
    Demo {
        component: "progress",
        name: "progress_controlled",
        render: demo_progress_controlled::DemoProgressControlled,
    },
    Demo {
        component: "progress",
        name: "progress_label",
        render: demo_progress_label::DemoProgressLabel,
    },
    Demo {
        component: "radio_button",
        name: "radio_button",
        render: demo_radio_button::DemoRadioButton,
    },
    Demo {
        component: "radio_button",
        name: "radio_button_custom",
        render: demo_radio_button_custom::DemoRadioButtonCustom,
    },
    Demo {
        component: "radio_button_group",
        name: "radio_button_group",
        render: demo_radio_button_group::DemoRadioButtonGroup,
    },
    Demo {
        component: "scroll_area",
        name: "scroll_area",
        render: demo_scroll_area::DemoScrollArea,
    },
    Demo {
        component: "scroll_area",
        name: "scroll_area_horizontal",
        render: demo_scroll_area_horizontal::DemoScrollAreaHorizontal,
    },
    Demo {
        component: "scroll_area",
        name: "scroll_area_snap",
        render: demo_scroll_area_snap::DemoScrollAreaSnap,
    },
    Demo {
        component: "select",
        name: "select",
        render: demo_select::DemoSelect,
    },
    Demo {
        component: "select",
        name: "select_scrollable",
        render: demo_select_scrollable::DemoSelectScrollable,
    },
    Demo {
        component: "separator",
        name: "separator",
        render: demo_separator::DemoSeparator,
    },
    Demo {
        component: "sheet",
        name: "sheet",
        render: demo_sheet::DemoSheet,
    },
    Demo {
        component: "sheet",
        name: "sheet_directions",
        render: demo_sheet_directions::DemoSheetDirections,
    },
    Demo {
        component: "sheet",
        name: "sheet_experimental",
        render: demo_sheet_experimental::DemoSheetExperimental,
    },
    Demo {
        component: "sheet",
        name: "sheet_no_close_button",
        render: demo_sheet_no_close_button::DemoSheetNoCloseButton,
    },
    Demo {
        component: "shimmer",
        name: "shimmer",
        render: demo_shimmer::DemoShimmer,
    },
    Demo {
        component: "skeleton",
        name: "skeleton",
        render: demo_skeleton::DemoSkeleton,
    },
    Demo {
        component: "skeleton",
        name: "skeleton_avatar",
        render: demo_skeleton_avatar::DemoSkeletonAvatar,
    },
    Demo {
        component: "skeleton",
        name: "skeleton_form",
        render: demo_skeleton_form::DemoSkeletonForm,
    },
    Demo {
        component: "skeleton",
        name: "skeleton_image",
        render: demo_skeleton_image::DemoSkeletonImage,
    },
    Demo {
        component: "skeleton",
        name: "skeleton_table",
        render: demo_skeleton_table::DemoSkeletonTable,
    },
    Demo {
        component: "skeleton",
        name: "skeleton_text",
        render: demo_skeleton_text::DemoSkeletonText,
    },
    Demo {
        component: "spinner",
        name: "spinner",
        render: demo_spinner::DemoSpinner,
    },
    Demo {
        component: "spinner",
        name: "spinner_button",
        render: demo_spinner_button::DemoSpinnerButton,
    },
    Demo {
        component: "status",
        name: "status",
        render: demo_status::DemoStatus,
    },
    Demo {
        component: "status",
        name: "status_variants",
        render: demo_status_variants::DemoStatusVariants,
    },
    Demo {
        component: "switch",
        name: "switch",
        render: demo_switch::DemoSwitch,
    },
    Demo {
        component: "switch",
        name: "switch_choice_card",
        render: demo_switch_choice_card::DemoSwitchChoiceCard,
    },
    Demo {
        component: "table",
        name: "table",
        render: demo_table::DemoTable,
    },
    Demo {
        component: "tabs",
        name: "tabs",
        render: demo_tabs::DemoTabs,
    },
    Demo {
        component: "tabs",
        name: "tabs_line",
        render: demo_tabs_line::DemoTabsLine,
    },
    Demo {
        component: "tabs",
        name: "tabs_vertical",
        render: demo_tabs_vertical::DemoTabsVertical,
    },
    Demo {
        component: "textarea",
        name: "textarea",
        render: demo_textarea::DemoTextarea,
    },
    Demo {
        component: "toggle_group",
        name: "toggle_group",
        render: demo_toggle_group::DemoToggleGroup,
    },
    Demo {
        component: "toggle_group",
        name: "toggle_group_font_weight",
        render: demo_toggle_group_font_weight::DemoToggleGroupFontWeight,
    },
    Demo {
        component: "toggle_group",
        name: "toggle_group_outline",
        render: demo_toggle_group_outline::DemoToggleGroupOutline,
    },
    Demo {
        component: "toggle_group",
        name: "toggle_group_spacing",
        render: demo_toggle_group_spacing::DemoToggleGroupSpacing,
    },
    Demo {
        component: "toggle_group",
        name: "toggle_group_vertical",
        render: demo_toggle_group_vertical::DemoToggleGroupVertical,
    },
    Demo {
        component: "tooltip",
        name: "tooltip",
        render: demo_tooltip::DemoTooltip,
    },
    Demo {
        component: "dot_matrix",
        name: "dot_matrix_states",
        render: gallery_agent::DotMatrixStates,
    },
    Demo {
        component: "session_indicator",
        name: "session_indicator",
        render: gallery_agent::SessionIndicators,
    },
    Demo {
        component: "trace",
        name: "trace_steps",
        render: gallery_agent::TraceSteps,
    },
    Demo {
        component: "markdown",
        name: "markdown_message",
        render: gallery_agent::MarkdownMessage,
    },
    Demo {
        component: "terminal",
        name: "terminal_states",
        render: gallery_agent::TerminalStates,
    },
    Demo {
        component: "stack_trace",
        name: "stack_trace",
        render: gallery_agent::StackTraceDemo,
    },
    Demo {
        component: "test_results",
        name: "test_results",
        render: gallery_agent::TestResultsDemo,
    },
    Demo {
        component: "queue",
        name: "queue",
        render: gallery_agent::QueueDemo,
    },
    Demo {
        component: "chain_of_thought",
        name: "chain_of_thought",
        render: gallery_agent::ChainOfThoughtDemo,
    },
    Demo {
        component: "sources",
        name: "sources",
        render: gallery_agent::SourcesDemo,
    },
    Demo {
        component: "file_tree",
        name: "file_tree",
        render: gallery_agent::FileTreeDemo,
    },
    Demo {
        component: "code_block",
        name: "code_block",
        render: gallery_agent::CodeBlockDemo,
    },
    Demo {
        component: "confirmation",
        name: "confirmation",
        render: gallery_agent::ConfirmationDemo,
    },
    Demo {
        component: "questionnaire",
        name: "questionnaire",
        render: gallery_agent::QuestionnaireDemo,
    },
    Demo {
        component: "prompt_input",
        name: "prompt_input",
        render: gallery_agent::PromptInputDemo,
    },
    Demo {
        component: "suggestion",
        name: "suggestion",
        render: gallery_agent::SuggestionDemo,
    },
    Demo {
        component: "checkpoint",
        name: "checkpoint",
        render: gallery_agent::CheckpointDemo,
    },
    Demo {
        component: "context",
        name: "context",
        render: gallery_agent::ContextDemo,
    },
    Demo {
        component: "model_selector",
        name: "model_selector",
        render: gallery_agent::ModelSelectorDemo,
    },
    Demo {
        component: "message_list",
        name: "message_list",
        render: gallery_agent::MessageListDemo,
    },
    Demo {
        component: "streaming_text",
        name: "streaming_text",
        render: gallery_agent::StreamingTextDemo,
    },
    Demo {
        component: "user_bubble",
        name: "user_bubble",
        render: gallery_agent::UserBubbleDemo,
    },
];
