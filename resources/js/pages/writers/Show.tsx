import AppLayout from '../../layouts/AppLayout';

interface Props {
    writer: {
        pen_name: string;
        bio: string | null;
    };
}

export default function Show({ writer }: Props) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">{writer.pen_name}</h1>
            {writer.bio ? (
                <p className="whitespace-pre-line text-zinc-700">{writer.bio}</p>
            ) : (
                <p className="text-zinc-500">{writer.pen_name} has not written a bio yet.</p>
            )}
        </AppLayout>
    );
}
