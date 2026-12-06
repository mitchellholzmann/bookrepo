import { Form, Link } from '@inertiajs/react';

import DeleteSection from '../../../components/DeleteSection';
import Field from '../../../components/Field';
import SubmitButton from '../../../components/SubmitButton';
import TextAreaField from '../../../components/TextAreaField';
import TierPointsField from '../../../components/TierPointsField';
import TierPriceField from '../../../components/TierPriceField';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    tier: {
        id: number;
        name: string;
        description: string | null;
        price: number | null;
        points: number;
    };
    currency: string;
    in_use: boolean;
}

export default function Edit({ tier, currency, in_use: inUse }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/writing/tiers" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    All tiers
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{tier.name}</h1>
            <Form action={`/writing/tiers/${tier.id}`} method="put" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Name"
                            name="name"
                            defaultValue={tier.name}
                            maxLength={100}
                            required
                            error={errors.name}
                        />
                        <TextAreaField
                            label="What supporters get"
                            name="description"
                            defaultValue={tier.description ?? ''}
                            rows={3}
                            maxLength={500}
                            error={errors.description}
                        />
                        <TierPriceField price={tier.price} currency={currency} error={errors.price} />
                        <TierPointsField points={tier.points} error={errors.points} />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            {inUse ? (
                <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                        Delete this tier
                    </h2>
                    <p className="text-sm text-zinc-600">
                        This tier cannot be deleted. Chapters or posts are kept for it, or readers have paid for it.
                    </p>
                </section>
            ) : (
                <DeleteSection
                    action={`/writing/tiers/${tier.id}`}
                    heading="Delete this tier"
                    warning="A deleted tier cannot be brought back. Readers who have this tier lose it."
                    label="Delete tier"
                />
            )}
        </AppLayout>
    );
}
