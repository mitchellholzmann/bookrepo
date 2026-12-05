import AppLayout from '../layouts/AppLayout';

interface Props {
    laravelVersion: string;
}

export default function About({ laravelVersion }: Props) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">About</h1>
            <p className="text-zinc-600">
                Navigating here with Inertia&apos;s <code className="text-sm">&lt;Link&gt;</code> fetches only this
                page&apos;s props as JSON. The browser does not reload the page.
            </p>
            <dl className="rounded-lg border border-zinc-200 bg-white p-4 text-sm">
                <dt className="text-zinc-500">Laravel for Rust</dt>
                <dd className="font-mono">v{laravelVersion}</dd>
            </dl>
        </AppLayout>
    );
}
