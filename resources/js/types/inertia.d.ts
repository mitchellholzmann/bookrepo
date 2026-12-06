import '@inertiajs/core';

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            auth: {
                user: { name: string; is_writer: boolean; is_admin: boolean } | null;
            };
            status: string | null;
        };
    }
}
