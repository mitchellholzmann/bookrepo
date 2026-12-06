import { Form, Link } from '@inertiajs/react';

import Field from '../../../components/Field';
import SubmitButton from '../../../components/SubmitButton';
import TextAreaField from '../../../components/TextAreaField';
import TierPointsField from '../../../components/TierPointsField';
import TierPriceField from '../../../components/TierPriceField';
import AppLayout from '../../../layouts/AppLayout';

export default function Create({ currency }: { currency: string }) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/writing/tiers" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    All tiers
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">New tier</h1>
            <p className="max-w-xl text-zinc-600">A new tier becomes your highest tier.</p>
            <Form action="/writing/tiers" method="post" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Name" name="name" maxLength={100} required error={errors.name} />
                        <TextAreaField
                            label="What supporters get"
                            name="description"
                            rows={3}
                            maxLength={500}
                            error={errors.description}
                        />
                        <TierPriceField currency={currency} error={errors.price} />
                        <TierPointsField error={errors.points} />
                        <SubmitButton processing={processing}>Add tier</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
