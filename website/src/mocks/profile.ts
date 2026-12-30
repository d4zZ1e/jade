import type { Profile } from '@/components/examples/profile-validation'
import { waitForDemo } from './delay'

export const submitProfile = async (profile: Profile, signal: AbortSignal): Promise<Profile> => {
  await waitForDemo(signal)
  return { name: profile.name.trim(), email: profile.email.trim() }
}
