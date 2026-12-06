import StoryList, { type StoryCard } from '../../components/StoryList';
import AppLayout from '../../layouts/AppLayout';

export default function Index({ stories }: { stories: StoryCard[] }) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Stories you follow</h1>
            {stories.length > 0 ? (
                <StoryList stories={stories} />
            ) : (
                <p className="text-zinc-600">
                    You do not follow a story yet. Open a story and choose Follow, and it shows up here.
                </p>
            )}
        </AppLayout>
    );
}
