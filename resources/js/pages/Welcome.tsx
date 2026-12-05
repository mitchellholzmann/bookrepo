import { Link } from '@inertiajs/react';

import AppLayout from '../layouts/AppLayout';

export default function Welcome() {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Welcome</h1>
            <p className="text-zinc-600">
                This page is rendered by a Rust handler with <code className="text-sm">inertia::render</code> and
                displayed by a React component in <code className="text-sm">resources/js/pages/Welcome.tsx</code>.
            </p>
            <p>
                <Link href="/about" className="text-sm font-medium underline underline-offset-4">
                    Go to the About page →
                </Link>
            </p>
        </AppLayout>
    );
}
