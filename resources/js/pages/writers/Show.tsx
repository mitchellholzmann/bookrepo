import Avatar from '../../components/Avatar';
import StoryList, { type StoryCard } from '../../components/StoryList';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    writer: {
        pen_name: string;
        bio: string | null;
        avatar_url: string | null;
    };
    stories: StoryCard[];
}

export default function Show({ writer, stories }: Props) {
    return (
        <AppLayout>
            <div className="flex items-center gap-6">
                <Avatar url={writer.avatar_url} name={writer.pen_name} />
                <h1 className="text-3xl font-semibold tracking-tight">{writer.pen_name}</h1>
            </div>
            {writer.bio ? (
                <p className="whitespace-pre-line text-zinc-700">{writer.bio}</p>
            ) : (
                <p className="text-zinc-500">{writer.pen_name} has not written a bio yet.</p>
            )}
            {stories.length > 0 && (
                <section aria-labelledby="stories-heading" className="flex flex-col gap-4">
                    <h2 id="stories-heading" className="text-lg font-semibold tracking-tight">
                        Stories
                    </h2>
                    <StoryList stories={stories} />
                </section>
            )}
        </AppLayout>
    );
}
