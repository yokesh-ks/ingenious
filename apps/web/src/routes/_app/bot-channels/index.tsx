import { createFileRoute } from "@tanstack/react-router";
import { ChannelsPage } from "@/features/bots/channels";

export const Route = createFileRoute("/_app/bot-channels/")({ component: ChannelsPage });
